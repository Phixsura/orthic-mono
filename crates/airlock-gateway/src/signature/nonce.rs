//! Nonce cache for replay prevention.

use super::SignatureError;
use orthic_telemetry::warn_;
use redis::aio::ConnectionManager;

/// Redis-backed nonce cache for replay prevention.
#[derive(Clone)]
pub struct NonceCache {
    redis: ConnectionManager,
    ttl_secs: u64,
    key_prefix: String,
}

impl NonceCache {
    /// Create a new nonce cache.
    pub fn new(redis: ConnectionManager, ttl_secs: u64) -> Self {
        Self {
            redis,
            ttl_secs,
            key_prefix: "sig:nonce:".to_string(),
        }
    }

    /// Try to insert a nonce. Returns true if new, false if already exists.
    pub async fn try_insert(&self, nonce: &str) -> Result<bool, SignatureError> {
        let key = format!("{}{}", self.key_prefix, nonce);

        // SET key 1 NX EX ttl - atomic "set if not exists" with expiry
        let result: Option<String> = redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("NX")
            .arg("EX")
            .arg(self.ttl_secs)
            .query_async(&mut self.redis.clone())
            .await
            .map_err(|e| {
                warn_!(error = %e, "nonce cache redis error");
                SignatureError::CacheError(e.to_string())
            })?;

        // SET NX returns "OK" if set, None if key exists
        Ok(result.is_some())
    }
}
