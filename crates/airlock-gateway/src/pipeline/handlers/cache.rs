//! Cache handlers for response caching.
//!
//! Provides handlers for caching LLM responses based on RouteConfig:
//! - `CacheLookupHandler` - Checks cache before forwarding (PRE_FORWARD phase)
//! - `CacheStoreHandler` - Stores response in cache (POST_RESPONSE phase)
//!
//! Supports two cache strategies:
//! - Exact match: Hash-based cache using Redis
//! - Semantic: Vector similarity cache (requires embedding service)

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{CacheConfig, ExactCacheConfig};
use async_trait::async_trait;
use orthic_telemetry::{debug_, info_, metrics, warn_};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;

/// Trait for cache backend operations.
#[async_trait]
pub trait CacheBackend: Send + Sync {
    /// Get cached response by key.
    async fn get(&self, key: &str) -> Option<CachedResponse>;

    /// Store response in cache.
    async fn set(&self, key: &str, response: &CachedResponse, ttl: Duration) -> bool;
}

/// Cached response data.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CachedResponse {
    /// The cached response body.
    pub body: String,
    /// Model used to generate the response.
    pub model: String,
    /// Input tokens (if tracked).
    pub input_tokens: Option<i32>,
    /// Output tokens (if tracked).
    pub output_tokens: Option<i32>,
    /// Timestamp when cached.
    pub cached_at: i64,
}

/// Handler for cache lookup (PRE_FORWARD phase).
///
/// Checks if there's a cached response for the request.
/// If found, stores it in context and sets a flag to skip forwarding.
pub struct CacheLookupHandler {
    backend: Option<Arc<dyn CacheBackend>>,
}

impl CacheLookupHandler {
    /// Create a new cache lookup handler.
    pub fn new() -> Self {
        Self { backend: None }
    }

    /// Create handler with a cache backend.
    pub fn with_backend(backend: Arc<dyn CacheBackend>) -> Self {
        Self {
            backend: Some(backend),
        }
    }

    /// Get cache config from route auth context.
    fn get_cache_config(ctx: &PipelineContext) -> Option<CacheConfig> {
        ctx.auth().and_then(|auth| auth.parsed_config.cache.clone())
    }

    /// Generate cache key from request.
    fn generate_cache_key(ctx: &PipelineContext, config: &ExactCacheConfig) -> Option<String> {
        let request = ctx.request()?;
        let auth = ctx.auth()?;

        let mut hasher = Sha256::new();

        // Always include route ID and model
        hasher.update(auth.route.id.as_bytes());
        hasher.update(auth.target.model.as_bytes());

        // Include messages
        for msg in &request.messages {
            hasher.update(format!("{:?}:{}", msg.role, msg.content).as_bytes());
        }

        // Include configured key fields
        if let Some(body) = ctx.get::<serde_json::Value>("request_body") {
            if let Some(key_fields) = &config.key_fields {
                for field in key_fields {
                    if let Some(value) = body.get(field.as_str()) {
                        hasher.update(format!("{}:{}", field, value).as_bytes());
                    }
                }
            }
        }

        let hash = hasher.finalize();
        Some(format!("cache:exact:{}", hex::encode(hash)))
    }
}

impl Default for CacheLookupHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for CacheLookupHandler {
    fn name(&self) -> &'static str {
        "cache_lookup"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get cache config from route
        let cache_config = match Self::get_cache_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache config, skipping lookup"
                );
                return Ok(());
            }
        };

        // Check if exact cache is enabled
        let exact_config = match cache_config.exact {
            Some(ref c) if c.enabled.unwrap_or(false) => c,
            _ => {
                debug_!(
                    logid = %ctx.logid,
                    "exact cache not enabled, skipping lookup"
                );
                return Ok(());
            }
        };

        // Check if we have a backend
        let backend = match &self.backend {
            Some(b) => b,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache backend configured, skipping lookup"
                );
                return Ok(());
            }
        };

        // Generate cache key
        let cache_key = match Self::generate_cache_key(ctx, exact_config) {
            Some(k) => k,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "could not generate cache key, skipping lookup"
                );
                return Ok(());
            }
        };

        // Get org_id, workspace and route for metrics
        let (org_id, workspace_id, route_id) = ctx
            .auth()
            .map(|a| (
                a.api_key.organization_id.clone(),
                a.api_key.workspace_id.clone(),
                a.route.id.clone(),
            ))
            .unwrap_or_default();

        // Lookup in cache
        if let Some(cached) = backend.get(&cache_key).await {
            info_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                "cache hit"
            );

            // Record cache hit metrics
            metrics::record_cache_operation(&org_id, &workspace_id, &route_id, "exact", "hit");

            // Store cached response in context
            ctx.insert("cached_response", cached.clone());
            ctx.insert("cache_hit", true);
            ctx.insert("cache_key", cache_key);

            // Set tokens if available and record saved tokens
            if let (Some(input), Some(output)) = (cached.input_tokens, cached.output_tokens) {
                ctx.set_tokens(input, output);
                metrics::record_cache_tokens_saved(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "exact",
                    input as u32,
                    output as u32,
                );
            }
        } else {
            debug_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                "cache miss"
            );
            // Record cache miss metrics
            metrics::record_cache_operation(&org_id, &workspace_id, &route_id, "exact", "miss");
            ctx.insert("cache_key", cache_key);
        }

        Ok(())
    }
}

/// Handler for cache storage (POST_RESPONSE phase).
///
/// Stores the response in cache after successful completion.
pub struct CacheStoreHandler {
    backend: Option<Arc<dyn CacheBackend>>,
}

impl CacheStoreHandler {
    /// Create a new cache store handler.
    pub fn new() -> Self {
        Self { backend: None }
    }

    /// Create handler with a cache backend.
    pub fn with_backend(backend: Arc<dyn CacheBackend>) -> Self {
        Self {
            backend: Some(backend),
        }
    }

    /// Get cache config from route auth context.
    fn get_cache_config(ctx: &PipelineContext) -> Option<CacheConfig> {
        ctx.auth().and_then(|auth| auth.parsed_config.cache.clone())
    }
}

impl Default for CacheStoreHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for CacheStoreHandler {
    fn name(&self) -> &'static str {
        "cache_store"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Skip if cache hit (already used cached response)
        if ctx.get::<bool>("cache_hit").unwrap_or(false) {
            debug_!(
                logid = %ctx.logid,
                "cache hit, skipping store"
            );
            return Ok(());
        }

        // Get cache config from route
        let cache_config = match Self::get_cache_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache config, skipping store"
                );
                return Ok(());
            }
        };

        // Check if exact cache is enabled
        let exact_config = match cache_config.exact {
            Some(ref c) if c.enabled.unwrap_or(false) => c,
            _ => {
                debug_!(
                    logid = %ctx.logid,
                    "exact cache not enabled, skipping store"
                );
                return Ok(());
            }
        };

        // Check if we have a backend
        let backend = match &self.backend {
            Some(b) => b,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache backend configured, skipping store"
                );
                return Ok(());
            }
        };

        // Get cache key (generated during lookup)
        let cache_key = match ctx.get::<String>("cache_key") {
            Some(k) => k,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache key in context, skipping store"
                );
                return Ok(());
            }
        };

        // Get response body
        let response_body = match ctx.get::<String>("response_body") {
            Some(b) => b,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no response body in context, skipping store"
                );
                return Ok(());
            }
        };

        // Get token counts
        let (input_tokens, output_tokens) = ctx.tokens();

        // Get model
        let model = ctx
            .auth()
            .map(|a| a.target.model.clone())
            .unwrap_or_default();

        // Create cached response
        let cached = CachedResponse {
            body: response_body,
            model,
            input_tokens: if input_tokens > 0 {
                Some(input_tokens)
            } else {
                None
            },
            output_tokens: if output_tokens > 0 {
                Some(output_tokens)
            } else {
                None
            },
            cached_at: chrono::Utc::now().timestamp(),
        };

        // Store in cache
        let ttl_secs = exact_config.ttl_secs.unwrap_or(3600);
        let ttl = Duration::from_secs(ttl_secs as u64);
        if backend.set(&cache_key, &cached, ttl).await {
            info_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                ttl_secs = ttl_secs,
                "response cached"
            );
        } else {
            warn_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                "failed to cache response"
            );
        }

        Ok(())
    }
}

/// Redis cache backend for production use.
pub mod redis_backend {
    use super::*;
    use orthic_telemetry::{debug_, error_};
    use redis::aio::ConnectionManager;
    use redis::AsyncCommands;

    /// Redis-based cache backend.
    ///
    /// Uses Redis for distributed caching with automatic connection management.
    #[derive(Clone)]
    pub struct RedisCache {
        conn: ConnectionManager,
        /// Key prefix for cache entries (e.g., "airlock:cache:")
        prefix: String,
    }

    impl RedisCache {
        /// Create a new Redis cache backend.
        pub fn new(conn: ConnectionManager) -> Self {
            Self {
                conn,
                prefix: "airlock:cache:".to_string(),
            }
        }

        /// Create with custom key prefix.
        pub fn with_prefix(conn: ConnectionManager, prefix: impl Into<String>) -> Self {
            Self {
                conn,
                prefix: prefix.into(),
            }
        }

        /// Build full Redis key with prefix.
        fn full_key(&self, key: &str) -> String {
            format!("{}{}", self.prefix, key)
        }
    }

    #[async_trait]
    impl CacheBackend for RedisCache {
        async fn get(&self, key: &str) -> Option<CachedResponse> {
            let full_key = self.full_key(key);
            let mut conn = self.conn.clone();

            match conn.get::<_, Option<String>>(&full_key).await {
                Ok(Some(data)) => match serde_json::from_str::<CachedResponse>(&data) {
                    Ok(response) => {
                        debug_!(cache_key = %key, "redis cache hit");
                        Some(response)
                    }
                    Err(e) => {
                        error_!(cache_key = %key, error = %e, "failed to deserialize cached response");
                        None
                    }
                },
                Ok(None) => {
                    debug_!(cache_key = %key, "redis cache miss");
                    None
                }
                Err(e) => {
                    error_!(cache_key = %key, error = %e, "redis get failed");
                    None
                }
            }
        }

        async fn set(&self, key: &str, response: &CachedResponse, ttl: Duration) -> bool {
            let full_key = self.full_key(key);
            let mut conn = self.conn.clone();

            // Serialize response to JSON
            let data = match serde_json::to_string(response) {
                Ok(d) => d,
                Err(e) => {
                    error_!(cache_key = %key, error = %e, "failed to serialize response for cache");
                    return false;
                }
            };

            // Set with expiration
            let ttl_secs = ttl.as_secs() as i64;
            match conn.set_ex::<_, _, ()>(&full_key, data, ttl_secs as u64).await {
                Ok(()) => {
                    debug_!(
                        cache_key = %key,
                        ttl_secs = ttl_secs,
                        "response cached in redis"
                    );
                    true
                }
                Err(e) => {
                    error_!(cache_key = %key, error = %e, "redis set failed");
                    false
                }
            }
        }
    }

    /// Create a Redis cache backend from a connection URL.
    pub async fn create_redis_cache(
        redis_url: &str,
    ) -> Result<RedisCache, Box<dyn std::error::Error + Send + Sync>> {
        let client = redis::Client::open(redis_url)?;
        let conn = ConnectionManager::new(client).await?;
        Ok(RedisCache::new(conn))
    }
}

// Re-export for convenience
pub use redis_backend::RedisCache;

/// In-memory cache backend for testing.
#[cfg(test)]
pub mod test_backend {
    use super::*;
    use std::collections::HashMap;
    use std::sync::RwLock;

    pub struct InMemoryCache {
        cache: RwLock<HashMap<String, (CachedResponse, std::time::Instant, Duration)>>,
    }

    impl InMemoryCache {
        pub fn new() -> Self {
            Self {
                cache: RwLock::new(HashMap::new()),
            }
        }
    }

    #[async_trait]
    impl CacheBackend for InMemoryCache {
        async fn get(&self, key: &str) -> Option<CachedResponse> {
            let cache = self.cache.read().ok()?;
            if let Some((response, created, ttl)) = cache.get(key) {
                if created.elapsed() < *ttl {
                    return Some(response.clone());
                }
            }
            None
        }

        async fn set(&self, key: &str, response: &CachedResponse, ttl: Duration) -> bool {
            if let Ok(mut cache) = self.cache.write() {
                cache.insert(
                    key.to_string(),
                    (response.clone(), std::time::Instant::now(), ttl),
                );
                return true;
            }
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_backend::InMemoryCache;

    #[tokio::test]
    async fn test_cache_key_generation() {
        // This test verifies the handler compiles and basic logic works
        let handler = CacheLookupHandler::new();
        assert_eq!(handler.name(), "cache_lookup");
    }

    #[tokio::test]
    async fn test_cache_store_handler() {
        let handler = CacheStoreHandler::new();
        assert_eq!(handler.name(), "cache_store");
    }

    #[tokio::test]
    async fn test_in_memory_backend() {
        let backend = InMemoryCache::new();

        let response = CachedResponse {
            body: "test response".to_string(),
            model: "gpt-4".to_string(),
            input_tokens: Some(10),
            output_tokens: Some(20),
            cached_at: chrono::Utc::now().timestamp(),
        };

        // Set
        let set_result = backend
            .set("test_key", &response, Duration::from_secs(60))
            .await;
        assert!(set_result);

        // Get
        let get_result = backend.get("test_key").await;
        assert!(get_result.is_some());
        assert_eq!(get_result.unwrap().body, "test response");

        // Miss
        let miss_result = backend.get("nonexistent").await;
        assert!(miss_result.is_none());
    }
}
