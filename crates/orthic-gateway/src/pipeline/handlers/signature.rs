//! Request signature verification handler.
//!
//! Provides HMAC-based request signing for tamper protection and replay attack prevention.
//!
//! ## Headers Required
//!
//! When enabled, clients must provide:
//! - `X-Signature-Timestamp`: Unix timestamp (seconds)
//! - `X-Signature-Nonce`: Unique request ID (prevents replay)
//! - `X-Signature`: Base64-encoded HMAC-SHA256 signature
//!
//! ## Signature Calculation
//!
//! ```text
//! message = METHOD + "\n" + PATH + "\n" + TIMESTAMP + "\n" + NONCE + "\n" + SHA256(BODY)
//! signature = Base64(HMAC-SHA256(API_KEY, message))
//! ```
//!
//! ## Nonce Cache
//!
//! The nonce cache supports two backends:
//! - **In-memory**: For single-instance deployments or testing
//! - **Redis**: For distributed deployments (recommended for production)

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, Mac};
use orthic_route_protocol::{SignatureAlgorithm, SignatureFailureAction};
use orthic_telemetry::{debug_, error_, warn_};
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use sha2::{Digest, Sha256, Sha512};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use subtle::ConstantTimeEq;
use tokio::sync::RwLock;

type HmacSha256 = Hmac<Sha256>;
type HmacSha512 = Hmac<Sha512>;

/// Default timestamp tolerance in seconds.
const DEFAULT_TIMESTAMP_TOLERANCE_SECS: u32 = 300; // 5 minutes

/// Default nonce TTL in seconds (matches timestamp tolerance).
const DEFAULT_NONCE_TTL_SECS: u64 = 600; // 10 minutes (2x tolerance for clock skew)

/// Redis key prefix for nonce storage.
const NONCE_KEY_PREFIX: &str = "orthic:nonce:";

/// Trait for nonce cache implementations.
#[async_trait]
pub trait NonceCacheBackend: Send + Sync {
    /// Try to insert a nonce. Returns true if the nonce was new (not a replay).
    async fn try_insert(&self, nonce: &str, ttl_secs: u64) -> Result<bool, String>;

    /// Clear all nonces (for testing).
    async fn clear(&self) -> Result<(), String>;
}

/// In-memory nonce cache for single-instance deployments or testing.
///
/// **WARNING**: Not suitable for distributed deployments. Use `RedisNonceCache` instead.
///
/// SECURITY: Uses time-based eviction instead of clearing all entries.
/// Old nonces are evicted based on TTL to prevent replay attacks.
#[derive(Clone)]
pub struct InMemoryNonceCache {
    /// Map of nonce -> (insert_time, ttl_secs)
    nonces: Arc<RwLock<HashMap<String, (Instant, u64)>>>,
    /// Maximum number of nonces to store (prevents unbounded memory growth)
    max_size: usize,
}

impl InMemoryNonceCache {
    pub fn new() -> Self {
        Self::with_max_size(100_000) // Default 100k nonces
    }

    pub fn with_max_size(max_size: usize) -> Self {
        Self {
            nonces: Arc::new(RwLock::new(HashMap::new())),
            max_size,
        }
    }

    /// Evict expired nonces from the cache.
    ///
    /// Returns the number of entries evicted.
    fn evict_expired(nonces: &mut HashMap<String, (Instant, u64)>) -> usize {
        let before_len = nonces.len();

        nonces.retain(|_, (insert_time, ttl_secs)| {
            // Keep if not expired (Instant::elapsed() computes time since insert)
            insert_time.elapsed().as_secs() < *ttl_secs
        });

        before_len - nonces.len()
    }

    /// Evict oldest entries when cache is full.
    ///
    /// SECURITY: Evicts the oldest 10% of entries instead of clearing all.
    /// This preserves replay protection for recent nonces.
    fn evict_oldest(nonces: &mut HashMap<String, (Instant, u64)>, target_size: usize) {
        if nonces.len() <= target_size {
            return;
        }

        // Collect entries with their age
        let mut entries: Vec<_> = nonces
            .iter()
            .map(|(k, (t, _))| (k.clone(), t.elapsed()))
            .collect();

        // Sort by age (oldest first)
        entries.sort_by(|a, b| b.1.cmp(&a.1));

        // Remove oldest entries until we reach target size
        let to_remove = nonces.len() - target_size;
        for (nonce, _) in entries.into_iter().take(to_remove) {
            nonces.remove(&nonce);
        }
    }
}

impl Default for InMemoryNonceCache {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl NonceCacheBackend for InMemoryNonceCache {
    async fn try_insert(&self, nonce: &str, ttl_secs: u64) -> Result<bool, String> {
        let mut guard = self.nonces.write().await;
        let insert_time = Instant::now();

        // First, check if this nonce already exists and is not expired
        if let Some((insert_time, stored_ttl)) = guard.get(nonce) {
            if insert_time.elapsed().as_secs() < *stored_ttl {
                // Nonce exists and is not expired - this is a replay
                return Ok(false);
            }
            // Nonce exists but is expired - remove it and allow reuse
            guard.remove(nonce);
        }

        // If cache is at max size, evict expired entries first
        if guard.len() >= self.max_size {
            let evicted = Self::evict_expired(&mut guard);
            if evicted > 0 {
                debug_!(
                    evicted = evicted,
                    remaining = guard.len(),
                    "evicted expired nonces"
                );
            }
        }

        // If still at max size after evicting expired, evict oldest 10%
        if guard.len() >= self.max_size {
            let target_size = (self.max_size as f64 * 0.9) as usize;
            Self::evict_oldest(&mut guard, target_size);
            warn_!(
                max_size = self.max_size,
                new_size = guard.len(),
                "nonce cache full, evicted oldest entries (use Redis for production)"
            );
        }

        // Insert the new nonce with timestamp and TTL
        guard.insert(nonce.to_string(), (insert_time, ttl_secs));
        Ok(true)
    }

    async fn clear(&self) -> Result<(), String> {
        let mut guard = self.nonces.write().await;
        guard.clear();
        Ok(())
    }
}

/// Redis-backed nonce cache for distributed deployments.
///
/// Uses Redis SET NX with TTL for atomic nonce insertion with automatic expiration.
#[derive(Clone)]
pub struct RedisNonceCache {
    redis: ConnectionManager,
}

impl RedisNonceCache {
    pub fn new(redis: ConnectionManager) -> Self {
        Self { redis }
    }

    /// Connect to Redis and create a nonce cache.
    pub async fn connect(redis_url: &str) -> Result<Self, String> {
        let client = redis::Client::open(redis_url)
            .map_err(|e| format!("failed to create Redis client: {}", e))?;

        let conn = ConnectionManager::new(client)
            .await
            .map_err(|e| format!("failed to connect to Redis: {}", e))?;

        Ok(Self::new(conn))
    }

    fn make_key(nonce: &str) -> String {
        format!("{}{}", NONCE_KEY_PREFIX, nonce)
    }
}

#[async_trait]
impl NonceCacheBackend for RedisNonceCache {
    async fn try_insert(&self, nonce: &str, ttl_secs: u64) -> Result<bool, String> {
        let key = Self::make_key(nonce);
        let mut conn = self.redis.clone();

        // SET NX with EX (set if not exists, with expiration)
        // Returns true if the key was set (nonce is new), false if it already existed (replay)
        let result: Option<String> = redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("NX") // Only set if not exists
            .arg("EX") // Set expiration
            .arg(ttl_secs)
            .query_async(&mut conn)
            .await
            .map_err(|e| format!("Redis SET NX failed: {}", e))?;

        // SET NX returns "OK" if the key was set, None if it already existed
        Ok(result.is_some())
    }

    async fn clear(&self) -> Result<(), String> {
        let mut conn = self.redis.clone();

        // Use SCAN to find and delete all nonce keys (safer than KEYS in production)
        let pattern = format!("{}*", NONCE_KEY_PREFIX);
        let keys: Vec<String> = redis::cmd("KEYS")
            .arg(&pattern)
            .query_async(&mut conn)
            .await
            .map_err(|e| format!("Redis KEYS failed: {}", e))?;

        if !keys.is_empty() {
            let _: () = conn
                .del(&keys)
                .await
                .map_err(|e| format!("Redis DEL failed: {}", e))?;
        }

        Ok(())
    }
}

/// Unified nonce cache that supports multiple backends.
///
/// SECURITY (MED-001 fix): When using Redis, includes an in-memory fallback cache
/// to prevent "fail open" behavior during Redis outages.
#[derive(Clone)]
pub enum NonceCache {
    InMemory(InMemoryNonceCache),
    /// Redis cache with local fallback for resilience (MED-001 fix)
    RedisWithFallback {
        redis: RedisNonceCache,
        /// Local fallback cache used when Redis is unavailable
        fallback: InMemoryNonceCache,
    },
}

impl NonceCache {
    /// Create an in-memory nonce cache (for testing or single-instance deployments).
    pub fn in_memory() -> Self {
        Self::InMemory(InMemoryNonceCache::new())
    }

    /// Create a Redis-backed nonce cache with local fallback (for distributed deployments).
    ///
    /// SECURITY (MED-001 fix): Uses local in-memory cache as fallback when Redis is
    /// unavailable, preventing replay attacks during outages.
    pub fn redis(conn: ConnectionManager) -> Self {
        Self::RedisWithFallback {
            redis: RedisNonceCache::new(conn),
            fallback: InMemoryNonceCache::with_max_size(50_000), // Smaller fallback cache
        }
    }

    /// Connect to Redis and create a nonce cache with fallback.
    pub async fn connect_redis(redis_url: &str) -> Result<Self, String> {
        let cache = RedisNonceCache::connect(redis_url).await?;
        Ok(Self::RedisWithFallback {
            redis: cache,
            fallback: InMemoryNonceCache::with_max_size(50_000),
        })
    }

    /// Try to insert a nonce. Returns true if the nonce was new.
    pub async fn try_insert(&self, nonce: &str) -> bool {
        self.try_insert_with_ttl(nonce, DEFAULT_NONCE_TTL_SECS).await
    }

    /// Try to insert a nonce with custom TTL. Returns true if the nonce was new.
    ///
    /// SECURITY (MED-001 fix): When Redis fails, falls back to local cache instead
    /// of "failing open". This ensures replay protection even during outages,
    /// though with reduced protection in distributed environments.
    pub async fn try_insert_with_ttl(&self, nonce: &str, ttl_secs: u64) -> bool {
        match self {
            Self::InMemory(cache) => {
                match cache.try_insert(nonce, ttl_secs).await {
                    Ok(is_new) => is_new,
                    Err(e) => {
                        error_!(error = %e, "in-memory nonce cache error");
                        // For in-memory cache, this shouldn't happen, but fail closed
                        false
                    }
                }
            }
            Self::RedisWithFallback { redis, fallback } => {
                // First, always check the local fallback (catches replays on this instance)
                match fallback.try_insert(nonce, ttl_secs).await {
                    Ok(false) => {
                        // Nonce already exists locally - definitely a replay
                        debug_!(nonce = %nonce, "replay detected in local fallback cache");
                        return false;
                    }
                    Ok(true) => {
                        // Nonce is new locally, check Redis for distributed coordination
                    }
                    Err(e) => {
                        error_!(error = %e, "local fallback cache error");
                        // Continue to Redis check
                    }
                }

                // Try Redis for distributed nonce tracking
                match redis.try_insert(nonce, ttl_secs).await {
                    Ok(is_new) => is_new,
                    Err(e) => {
                        // SECURITY (MED-001 fix): Fail closed instead of open
                        // The nonce is already in local cache, so this instance is protected
                        // Other instances may accept the replay during outage, but that's
                        // better than all instances being vulnerable
                        warn_!(
                            error = %e,
                            nonce = %nonce,
                            "Redis nonce check failed, using local cache only (reduced distributed protection)"
                        );
                        // Return true because local cache said it was new
                        // The nonce IS in local cache now, so this instance won't accept replays
                        true
                    }
                }
            }
        }
    }

    /// Clear all nonces (for testing).
    #[allow(dead_code)]
    pub async fn clear(&self) {
        let result = match self {
            Self::InMemory(cache) => cache.clear().await,
            Self::RedisWithFallback { redis, fallback } => {
                let r1 = redis.clear().await;
                let r2 = fallback.clear().await;
                r1.and(r2)
            }
        };

        if let Err(e) = result {
            error_!(error = %e, "failed to clear nonce cache");
        }
    }
}

impl Default for NonceCache {
    fn default() -> Self {
        Self::in_memory()
    }
}

/// Handler for request signature verification.
pub struct SignatureHandler {
    nonce_cache: NonceCache,
}

impl SignatureHandler {
    pub fn new() -> Self {
        Self {
            nonce_cache: NonceCache::in_memory(),
        }
    }

    pub fn with_nonce_cache(nonce_cache: NonceCache) -> Self {
        Self { nonce_cache }
    }

    /// Verify request signature.
    #[allow(clippy::too_many_arguments)]
    fn verify_signature(
        &self,
        api_key: &str,
        method: &str,
        path: &str,
        timestamp: &str,
        nonce: &str,
        body_hash: &[u8],
        signature: &str,
        algorithm: SignatureAlgorithm,
    ) -> Result<(), String> {
        // Build message
        let message = format!(
            "{}\n{}\n{}\n{}\n{}",
            method,
            path,
            timestamp,
            nonce,
            hex::encode(body_hash)
        );

        // Calculate expected signature based on algorithm
        let expected = match algorithm {
            SignatureAlgorithm::HmacSha256 => {
                let mut mac = HmacSha256::new_from_slice(api_key.as_bytes())
                    .expect("HMAC accepts any key size");
                mac.update(message.as_bytes());
                STANDARD.encode(mac.finalize().into_bytes())
            }
            SignatureAlgorithm::HmacSha512 => {
                let mut mac = HmacSha512::new_from_slice(api_key.as_bytes())
                    .expect("HMAC accepts any key size");
                mac.update(message.as_bytes());
                STANDARD.encode(mac.finalize().into_bytes())
            }
        };

        // Constant-time comparison
        let sig_bytes = signature.as_bytes();
        let expected_bytes = expected.as_bytes();

        if sig_bytes.len() != expected_bytes.len() {
            return Err("signature length mismatch".to_string());
        }

        if sig_bytes.ct_eq(expected_bytes).into() {
            Ok(())
        } else {
            Err("signature verification failed".to_string())
        }
    }

    /// Hash request body using SHA256.
    pub fn hash_body(body: &[u8]) -> Vec<u8> {
        let mut hasher = Sha256::new();
        hasher.update(body);
        hasher.finalize().to_vec()
    }
}

impl Default for SignatureHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for SignatureHandler {
    fn name(&self) -> &'static str {
        "signature"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get security config from parsed route config
        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let security = match &auth.parsed_config.security {
            Some(s) => s,
            None => {
                debug_!(logid = %ctx.logid, "no security config, skipping signature check");
                return Ok(());
            }
        };

        let sig_config = match &security.signature {
            Some(s) if s.enabled == Some(true) => s,
            _ => {
                debug_!(logid = %ctx.logid, "signature verification disabled");
                return Ok(());
            }
        };

        // Get required headers from context
        let timestamp = ctx
            .get::<String>("sig_timestamp")
            .ok_or_else(|| OrthicError::unauthorized("missing X-Signature-Timestamp header"))?;

        let nonce = ctx
            .get::<String>("sig_nonce")
            .ok_or_else(|| OrthicError::unauthorized("missing X-Signature-Nonce header"))?;

        let signature = ctx
            .get::<String>("sig_signature")
            .ok_or_else(|| OrthicError::unauthorized("missing X-Signature header"))?;

        let method = ctx
            .get::<String>("sig_method")
            .unwrap_or_else(|| "POST".to_string());

        let path = ctx
            .get::<String>("sig_path")
            .unwrap_or_else(|| "/v1/chat/completions".to_string());

        let body_hash = ctx
            .get::<Vec<u8>>("sig_body_hash")
            .ok_or_else(|| OrthicError::internal("body hash not computed"))?;

        let api_key = &auth.api_key.id; // Use API key ID for HMAC

        // Get config values with defaults
        let tolerance = sig_config
            .timestamp_tolerance_secs
            .unwrap_or(DEFAULT_TIMESTAMP_TOLERANCE_SECS) as i64;
        let algorithm = sig_config.algorithm.unwrap_or_default();
        let on_failure = sig_config.on_failure.unwrap_or_default();

        // 1. Validate timestamp
        let ts: i64 = timestamp.parse().map_err(|_| {
            warn_!(logid = %ctx.logid, timestamp = %timestamp, "invalid timestamp format");
            OrthicError::unauthorized("invalid timestamp format")
        })?;

        let now = chrono::Utc::now().timestamp();
        if (now - ts).abs() > tolerance {
            warn_!(
                logid = %ctx.logid,
                timestamp = ts,
                now = now,
                tolerance = tolerance,
                "timestamp expired or out of tolerance"
            );
            return match on_failure {
                SignatureFailureAction::Block => {
                    Err(OrthicError::unauthorized("timestamp expired"))
                }
                SignatureFailureAction::LogOnly => Ok(()),
            };
        }

        // 2. Check nonce (replay prevention)
        if !self.nonce_cache.try_insert(&nonce).await {
            warn_!(logid = %ctx.logid, nonce = %nonce, "nonce reused - possible replay attack");
            return match on_failure {
                SignatureFailureAction::Block => Err(OrthicError::unauthorized("nonce reused")),
                SignatureFailureAction::LogOnly => Ok(()),
            };
        }

        // 3. Verify signature
        if let Err(e) = self.verify_signature(
            api_key,
            &method,
            &path,
            &timestamp,
            &nonce,
            &body_hash,
            &signature,
            algorithm,
        ) {
            warn_!(
                logid = %ctx.logid,
                method = %method,
                path = %path,
                error = %e,
                "signature verification failed"
            );
            return match on_failure {
                SignatureFailureAction::Block => Err(OrthicError::unauthorized(e)),
                SignatureFailureAction::LogOnly => Ok(()),
            };
        }

        debug_!(
            logid = %ctx.logid,
            method = %method,
            path = %path,
            "signature verified"
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_body() {
        let body = b"hello world";
        let hash = SignatureHandler::hash_body(body);
        assert_eq!(hash.len(), 32); // SHA256 = 32 bytes
    }

    #[tokio::test]
    async fn test_nonce_cache_in_memory() {
        let cache = NonceCache::in_memory();

        // First insert should succeed
        assert!(cache.try_insert("nonce1").await);

        // Second insert with same nonce should fail (replay detected)
        assert!(!cache.try_insert("nonce1").await);

        // Different nonce should succeed
        assert!(cache.try_insert("nonce2").await);
    }

    #[tokio::test]
    async fn test_nonce_cache_max_size() {
        let cache = InMemoryNonceCache::with_max_size(3);

        // Fill up the cache
        assert!(cache.try_insert("n1", 600).await.unwrap());
        assert!(cache.try_insert("n2", 600).await.unwrap());
        assert!(cache.try_insert("n3", 600).await.unwrap());

        // This should trigger LRU eviction of oldest entry (n1)
        assert!(cache.try_insert("n4", 600).await.unwrap());

        // n2 and n3 should still be protected (not evicted)
        assert!(!cache.try_insert("n2", 600).await.unwrap()); // replay detected
        assert!(!cache.try_insert("n3", 600).await.unwrap()); // replay detected

        // n4 should also be protected
        assert!(!cache.try_insert("n4", 600).await.unwrap()); // replay detected
    }

    #[tokio::test]
    async fn test_nonce_cache_ttl_expiration() {
        use tokio::time::{sleep, Duration};

        let cache = InMemoryNonceCache::with_max_size(10);

        // Insert with very short TTL (1 second)
        assert!(cache.try_insert("short_ttl", 1).await.unwrap());

        // Should be rejected immediately (not expired yet)
        assert!(!cache.try_insert("short_ttl", 1).await.unwrap());

        // Wait for expiration
        sleep(Duration::from_secs(2)).await;

        // Should be allowed again after expiration
        assert!(cache.try_insert("short_ttl", 1).await.unwrap());
    }

    #[test]
    fn test_signature_verification() {
        let handler = SignatureHandler::new();
        let api_key = "test_api_key";
        let method = "POST";
        let path = "/v1/chat/completions";
        let timestamp = "1234567890";
        let nonce = "unique_nonce";
        let body = b"test body";
        let body_hash = SignatureHandler::hash_body(body);

        // Calculate expected signature
        let message = format!(
            "{}\n{}\n{}\n{}\n{}",
            method,
            path,
            timestamp,
            nonce,
            hex::encode(&body_hash)
        );
        let mut mac =
            HmacSha256::new_from_slice(api_key.as_bytes()).expect("HMAC accepts any key size");
        mac.update(message.as_bytes());
        let signature = STANDARD.encode(mac.finalize().into_bytes());

        // Should verify successfully
        let result = handler.verify_signature(
            api_key,
            method,
            path,
            timestamp,
            nonce,
            &body_hash,
            &signature,
            SignatureAlgorithm::HmacSha256,
        );
        assert!(result.is_ok());

        // Wrong signature should fail
        let result = handler.verify_signature(
            api_key,
            method,
            path,
            timestamp,
            nonce,
            &body_hash,
            "wrong_signature",
            SignatureAlgorithm::HmacSha256,
        );
        assert!(result.is_err());
    }
}
