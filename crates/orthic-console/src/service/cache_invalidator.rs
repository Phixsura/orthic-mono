//! Cache invalidation service for Console → Gateway communication.
//!
//! When Console modifies configuration (routes, providers, API keys),
//! this service broadcasts invalidation messages via Redis Pub/Sub
//! to ensure all Gateway instances clear their caches immediately.
//!
//! # Architecture
//!
//! ```text
//! Console (orthic-console)           Gateway (orthic-gateway)
//! ┌─────────────────────┐            ┌─────────────────────┐
//! │  RouteService       │            │  GatewayCache       │
//! │  ProviderService    │─── Redis ──│  ┌───────────────┐  │
//! │  ApiKeyService      │   Pub/Sub  │  │  Moka L1      │  │
//! │         │           │            │  │  (invalidate) │  │
//! │         ▼           │            │  └───────────────┘  │
//! │  CacheInvalidator   │            │                     │
//! └─────────────────────┘            └─────────────────────┘
//! ```
//!
//! # Message Format
//!
//! Uses the same format as `orthic-storage::cached`:
//! - `provider:{id}` - Invalidate specific provider
//! - `apikey:{hash}` - Invalidate specific API key (by hash)
//! - `route:{workspace_id}:{route_name}` - Invalidate route and all configs
//! - `all` - Invalidate all caches

use orthic_common::redis_keys;
use orthic_telemetry::{debug_, info_, warn_};
use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Client};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Cache invalidation message types.
///
/// Must match `orthic_storage::cached::InvalidationMessage`.
#[derive(Debug, Clone)]
pub enum InvalidationMessage {
    /// Invalidate a specific provider by ID.
    Provider(String),
    /// Invalidate a specific API key by its hash.
    ApiKey(String),
    /// Invalidate a route (by workspace_id:route_name, includes all configs).
    Route(String),
    /// Invalidate all caches.
    All,
}

impl InvalidationMessage {
    fn to_redis_message(&self) -> String {
        match self {
            Self::Provider(id) => format!("provider:{}", id),
            Self::ApiKey(hash) => format!("apikey:{}", hash),
            Self::Route(key) => format!("route:{}", key),
            Self::All => "all".to_string(),
        }
    }
}

/// Statistics for cache invalidation operations.
#[derive(Debug, Clone, Default)]
pub struct InvalidationStats {
    pub providers_invalidated: u64,
    pub api_keys_invalidated: u64,
    pub routes_invalidated: u64,
    pub total_broadcasts: u64,
    pub failed_broadcasts: u64,
}

/// Cache invalidation service.
///
/// Broadcasts cache invalidation messages to Gateway instances via Redis Pub/Sub.
/// If Redis is not configured, operations are no-ops (logged as warnings).
#[derive(Clone)]
pub struct CacheInvalidator {
    redis: Option<ConnectionManager>,
    providers_invalidated: Arc<AtomicU64>,
    api_keys_invalidated: Arc<AtomicU64>,
    routes_invalidated: Arc<AtomicU64>,
    total_broadcasts: Arc<AtomicU64>,
    failed_broadcasts: Arc<AtomicU64>,
}

impl CacheInvalidator {
    /// Create a new cache invalidator with Redis connection.
    pub async fn new(redis_url: &str) -> Result<Self, String> {
        let client = Client::open(redis_url)
            .map_err(|e| format!("failed to open redis: {}", e))?;
        let conn = ConnectionManager::new(client)
            .await
            .map_err(|e| format!("failed to connect redis: {}", e))?;

        info_!("cache invalidator connected to Redis");

        Ok(Self {
            redis: Some(conn),
            providers_invalidated: Arc::new(AtomicU64::new(0)),
            api_keys_invalidated: Arc::new(AtomicU64::new(0)),
            routes_invalidated: Arc::new(AtomicU64::new(0)),
            total_broadcasts: Arc::new(AtomicU64::new(0)),
            failed_broadcasts: Arc::new(AtomicU64::new(0)),
        })
    }

    /// Create a no-op cache invalidator (when Redis is not configured).
    ///
    /// Operations will log warnings but not fail.
    pub fn noop() -> Self {
        warn_!("cache invalidator created without Redis - invalidations will be no-ops");
        Self {
            redis: None,
            providers_invalidated: Arc::new(AtomicU64::new(0)),
            api_keys_invalidated: Arc::new(AtomicU64::new(0)),
            routes_invalidated: Arc::new(AtomicU64::new(0)),
            total_broadcasts: Arc::new(AtomicU64::new(0)),
            failed_broadcasts: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Check if Redis is configured.
    pub fn is_configured(&self) -> bool {
        self.redis.is_some()
    }

    /// Ping Redis to verify connectivity.
    ///
    /// Returns Ok(()) if connected, Err with message if not.
    pub async fn ping(&self) -> Result<(), String> {
        let Some(ref redis) = self.redis else {
            return Err("Redis not configured".into());
        };

        let mut conn = redis.clone();
        redis::cmd("PING")
            .query_async::<()>(&mut conn)
            .await
            .map_err(|e| format!("Redis ping failed: {}", e))
    }

    /// Get invalidation statistics.
    pub fn stats(&self) -> InvalidationStats {
        InvalidationStats {
            providers_invalidated: self.providers_invalidated.load(Ordering::Relaxed),
            api_keys_invalidated: self.api_keys_invalidated.load(Ordering::Relaxed),
            routes_invalidated: self.routes_invalidated.load(Ordering::Relaxed),
            total_broadcasts: self.total_broadcasts.load(Ordering::Relaxed),
            failed_broadcasts: self.failed_broadcasts.load(Ordering::Relaxed),
        }
    }

    /// Broadcast a cache invalidation message.
    async fn broadcast(&self, msg: InvalidationMessage) {
        let Some(ref redis) = self.redis else {
            debug_!(msg = ?msg, "cache invalidation skipped (no Redis)");
            return;
        };

        let mut conn = redis.clone();
        let payload = msg.to_redis_message();

        // Double invalidation: broadcast twice to handle TOCTOU race
        // (matches GatewayCache::invalidate_before_write pattern)
        for _ in 0..2 {
            match conn
                .publish::<_, _, ()>(redis_keys::cache::INVALIDATION_CHANNEL, &payload)
                .await
            {
                Ok(_) => {
                    self.total_broadcasts.fetch_add(1, Ordering::Relaxed);
                }
                Err(e) => {
                    self.failed_broadcasts.fetch_add(1, Ordering::Relaxed);
                    warn_!(error = %e, payload = %payload, "failed to broadcast cache invalidation");
                }
            }
        }
    }

    /// Invalidate a provider cache.
    ///
    /// Call after creating, updating, or deleting a provider.
    pub async fn invalidate_provider(&self, provider_id: &str) {
        debug_!(provider_id = %provider_id, "invalidating provider cache");
        self.broadcast(InvalidationMessage::Provider(provider_id.to_string()))
            .await;
        self.providers_invalidated.fetch_add(1, Ordering::Relaxed);
    }

    /// Invalidate an API key cache.
    ///
    /// Call after creating, updating, revoking, or deleting an API key.
    /// Uses the key hash for invalidation (not the key ID).
    pub async fn invalidate_api_key(&self, key_hash: &str) {
        debug_!("invalidating api_key cache");
        self.broadcast(InvalidationMessage::ApiKey(key_hash.to_string()))
            .await;
        self.api_keys_invalidated.fetch_add(1, Ordering::Relaxed);
    }

    /// Invalidate a route cache.
    ///
    /// Call after creating, updating, or deleting a route or route config.
    /// Invalidates all configs for the route (all tags).
    pub async fn invalidate_route(&self, workspace_id: &str, route_name: &str) {
        let key = format!("{}:{}", workspace_id, route_name);
        debug_!(workspace_id = %workspace_id, route_name = %route_name, "invalidating route cache");
        self.broadcast(InvalidationMessage::Route(key)).await;
        self.routes_invalidated.fetch_add(1, Ordering::Relaxed);
    }

    /// Invalidate all caches.
    ///
    /// Use sparingly - this clears all provider, API key, and route caches.
    pub async fn invalidate_all(&self) {
        info_!("invalidating all caches");
        self.broadcast(InvalidationMessage::All).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalidation_message_format() {
        assert_eq!(
            InvalidationMessage::Provider("prov_123".into()).to_redis_message(),
            "provider:prov_123"
        );
        assert_eq!(
            InvalidationMessage::ApiKey("abc123hash".into()).to_redis_message(),
            "apikey:abc123hash"
        );
        assert_eq!(
            InvalidationMessage::Route("ws_123:my-route".into()).to_redis_message(),
            "route:ws_123:my-route"
        );
        assert_eq!(InvalidationMessage::All.to_redis_message(), "all");
    }

    #[test]
    fn test_noop_invalidator() {
        let invalidator = CacheInvalidator::noop();
        assert!(invalidator.redis.is_none());
    }

    #[test]
    fn test_stats_default() {
        let stats = InvalidationStats::default();
        assert_eq!(stats.providers_invalidated, 0);
        assert_eq!(stats.api_keys_invalidated, 0);
        assert_eq!(stats.routes_invalidated, 0);
        assert_eq!(stats.total_broadcasts, 0);
        assert_eq!(stats.failed_broadcasts, 0);
    }
}
