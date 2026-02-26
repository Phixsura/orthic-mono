//! Cache backend types and implementations.

use async_trait::async_trait;
use moka::future::Cache as MokaCache;
use orthic_telemetry::{debug_, warn_};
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
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct CachedResponse {
    /// The cached response body.
    pub body: String,
    /// Model used to generate the response.
    pub model: String,
    /// Input tokens (if tracked).
    pub input_tokens: Option<i32>,
    /// Output tokens (if tracked).
    pub output_tokens: Option<i32>,
    /// Tokens served from provider cache (Anthropic: cache_read_input_tokens).
    /// These tokens cost 10% of regular input price.
    #[serde(default)]
    pub cached_input_tokens: Option<i32>,
    /// Tokens written to provider cache (Anthropic: cache_creation_input_tokens).
    /// These tokens cost 125% of regular input price.
    #[serde(default)]
    pub cache_write_tokens: Option<i32>,
    /// Timestamp when cached.
    pub cached_at: i64,
}

/// Two-tier cache backend combining memory (L1) and Redis (L2).
///
/// Architecture inspired by Helicone's kvCache.ts:
/// - L1 (memory): Fast access for hot data, auto-eviction
/// - L2 (Redis): Persistent distributed cache
///
/// Read path: L1 -> L2 (backfill L1 on L2 hit)
/// Write path: L1 + L2 (write-through)
pub struct TieredCache {
    /// L1: In-memory cache using moka
    memory: MokaCache<String, CachedResponse>,
    /// L2: Redis cache
    redis: Arc<dyn CacheBackend>,
    /// Default TTL for memory cache (shorter than Redis)
    #[allow(dead_code)]
    memory_ttl: Duration,
}

impl TieredCache {
    /// Default memory cache capacity
    const DEFAULT_MEMORY_CAPACITY: u64 = 1000;
    /// Default memory TTL (5 minutes)
    const DEFAULT_MEMORY_TTL: Duration = Duration::from_secs(300);

    /// Create a new tiered cache with default settings.
    pub fn new(redis: Arc<dyn CacheBackend>) -> Self {
        let memory = MokaCache::builder()
            .max_capacity(Self::DEFAULT_MEMORY_CAPACITY)
            .time_to_live(Self::DEFAULT_MEMORY_TTL)
            .build();

        Self {
            memory,
            redis,
            memory_ttl: Self::DEFAULT_MEMORY_TTL,
        }
    }

    /// Create with custom memory capacity and TTL.
    pub fn with_config(
        redis: Arc<dyn CacheBackend>,
        memory_capacity: u64,
        memory_ttl: Duration,
    ) -> Self {
        let memory = MokaCache::builder()
            .max_capacity(memory_capacity)
            .time_to_live(memory_ttl)
            .build();

        Self {
            memory,
            redis,
            memory_ttl,
        }
    }

    /// Get cache statistics for monitoring.
    pub fn stats(&self) -> TieredCacheStats {
        TieredCacheStats {
            memory_entry_count: self.memory.entry_count(),
            memory_weighted_size: self.memory.weighted_size(),
        }
    }
}

/// Cache statistics for monitoring.
#[derive(Debug, Clone)]
pub struct TieredCacheStats {
    pub memory_entry_count: u64,
    pub memory_weighted_size: u64,
}

#[async_trait]
impl CacheBackend for TieredCache {
    async fn get(&self, key: &str) -> Option<CachedResponse> {
        // L1: Check memory cache first
        if let Some(cached) = self.memory.get(key).await {
            debug_!(cache_key = %key, "L1 memory cache hit");
            return Some(cached);
        }

        // L2: Check Redis
        if let Some(cached) = self.redis.get(key).await {
            debug_!(cache_key = %key, "L2 Redis cache hit, backfilling L1");
            // Backfill L1 on L2 hit
            self.memory.insert(key.to_string(), cached.clone()).await;
            return Some(cached);
        }

        debug_!(cache_key = %key, "cache miss (L1 + L2)");
        None
    }

    async fn set(&self, key: &str, response: &CachedResponse, ttl: Duration) -> bool {
        // Write-through: L1 + L2
        self.memory.insert(key.to_string(), response.clone()).await;

        // L2 with full TTL
        let redis_result = self.redis.set(key, response, ttl).await;

        if redis_result {
            debug_!(
                cache_key = %key,
                ttl_secs = ttl.as_secs(),
                "cached in L1 + L2"
            );
        } else {
            warn_!(
                cache_key = %key,
                "cached in L1 only, L2 (Redis) write failed"
            );
        }

        redis_result
    }
}

/// Cache store configuration
pub struct CacheStoreConfig {
    /// Maximum TTL in seconds (Helicone: 365 days)
    pub max_ttl_secs: u32,
    /// Default TTL in seconds (Helicone: 7 days)
    pub default_ttl_secs: u32,
    /// Maximum retry attempts
    #[allow(dead_code)]
    pub max_retries: u32,
}

impl Default for CacheStoreConfig {
    fn default() -> Self {
        Self {
            max_ttl_secs: 60 * 60 * 24 * 365,   // 365 days
            default_ttl_secs: 60 * 60 * 24 * 7, // 7 days
            max_retries: 3,
        }
    }
}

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
