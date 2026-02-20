//! Cache handlers for response caching.
//!
//! Provides handlers for caching LLM responses based on RouteConfig:
//! - `CacheLookupHandler` - Checks cache before forwarding (PRE_FORWARD phase)
//! - `CacheStoreHandler` - Stores response in cache (POST_RESPONSE phase)
//!
//! Supports two cache strategies:
//! - Exact match: Hash-based cache using Redis with L1 memory cache
//! - Semantic: Vector similarity cache (requires embedding service)
//!
//! Architecture (inspired by Helicone):
//! - L1: In-memory cache (moka) for hot data, 5-minute TTL, 1000 entries max
//! - L2: Redis cache for persistence and distribution

mod backend;
mod handlers;
mod redis;

pub use backend::{CacheBackend, CachedResponse, TieredCache, TieredCacheStats};
pub use handlers::{CacheLookupHandler, CacheStoreHandler};
#[allow(unused_imports)]
pub use redis::{create_redis_cache, RedisCache};

/// Re-export redis_backend module for backwards compatibility.
pub mod redis_backend {
    pub use super::redis::{create_redis_cache, RedisCache};
}
