//! Redis cache backend for production use.

use super::backend::{CacheBackend, CachedResponse};
use async_trait::async_trait;
use orthic_telemetry::{debug_, error_};
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use std::time::Duration;

/// Redis-based cache backend.
///
/// Uses Redis for distributed caching with automatic connection management.
#[derive(Clone)]
pub struct RedisCache {
    conn: ConnectionManager,
    /// Key prefix for cache entries (e.g., "orthic:cache:")
    prefix: String,
}

impl RedisCache {
    /// Create a new Redis cache backend.
    pub fn new(conn: ConnectionManager) -> Self {
        Self {
            conn,
            prefix: "orthic:cache:".to_string(),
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
        match conn
            .set_ex::<_, _, ()>(&full_key, data, ttl_secs as u64)
            .await
        {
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
