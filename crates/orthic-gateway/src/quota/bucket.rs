//! Token bucket rate limiter.
//!
//! Provides smooth rate limiting using the token bucket algorithm.
//! More suitable than fixed window counters for high-throughput scenarios.

use orthic_common::{redis_keys, ErrorCode, OrthicError};
use redis::aio::ConnectionManager;
use redis::Script;

/// Lua script for token bucket algorithm.
///
/// Atomically:
/// 1. Refill tokens based on elapsed time
/// 2. Check if enough tokens available
/// 3. Consume token if allowed
///
/// Returns: [allowed (0/1), tokens_remaining]
const TOKEN_BUCKET_SCRIPT: &str = r#"
local key = KEYS[1]
local now = tonumber(ARGV[1])
local rate = tonumber(ARGV[2])
local capacity = tonumber(ARGV[3])
local requested = tonumber(ARGV[4])

-- Get current bucket state
local bucket = redis.call('HMGET', key, 'tokens', 'last_time')
local tokens = tonumber(bucket[1])
local last_time = tonumber(bucket[2])

-- Initialize if not exists
if tokens == nil then
    tokens = capacity
    last_time = now
end

-- Refill tokens based on elapsed time
local elapsed = math.max(0, now - last_time)
local refill = elapsed * rate / 1000
tokens = math.min(capacity, tokens + refill)

-- Check and consume
if tokens < requested then
    -- Not enough tokens, update state but don't consume
    redis.call('HMSET', key, 'tokens', tokens, 'last_time', now)
    redis.call('EXPIRE', key, 120)
    return {0, tokens}
end

-- Consume tokens
tokens = tokens - requested
redis.call('HMSET', key, 'tokens', tokens, 'last_time', now)
redis.call('EXPIRE', key, 120)

return {1, tokens}
"#;

/// Token bucket configuration.
#[derive(Debug, Clone)]
pub struct BucketConfig {
    /// Tokens generated per second.
    pub rate: f64,
    /// Maximum bucket capacity (burst size).
    pub capacity: f64,
}

impl BucketConfig {
    /// Create config from RPM limit.
    ///
    /// - rate = rpm / 60 (tokens per second)
    /// - capacity = rpm / 6 (allows ~10 second burst)
    /// - When rpm is 0, capacity is also 0 (blocks all requests)
    pub fn from_rpm(rpm: i32) -> Self {
        if rpm == 0 {
            return Self {
                rate: 0.0,
                capacity: 0.0,
            };
        }
        Self {
            rate: rpm as f64 / 60.0,
            capacity: (rpm as f64 / 6.0).max(1.0),
        }
    }

    /// Create config from TPM limit.
    ///
    /// - rate = tpm / 60 (tokens per second)
    /// - capacity = tpm / 6 (allows ~10 second burst)
    /// - When tpm is 0, capacity is also 0 (blocks all tokens)
    pub fn from_tpm(tpm: i32) -> Self {
        if tpm == 0 {
            return Self {
                rate: 0.0,
                capacity: 0.0,
            };
        }
        Self {
            rate: tpm as f64 / 60.0,
            capacity: (tpm as f64 / 6.0).max(1.0),
        }
    }
}

/// Token bucket result.
#[derive(Debug, Clone)]
pub struct BucketResult {
    /// Whether the request was allowed.
    pub allowed: bool,
    /// Remaining tokens after this request.
    pub remaining: f64,
}

/// Redis-backed token bucket rate limiter.
#[derive(Clone)]
pub struct TokenBucket {
    redis: ConnectionManager,
}

impl TokenBucket {
    /// Create a new token bucket with existing connection.
    pub fn new(redis: ConnectionManager) -> Self {
        Self { redis }
    }

    /// Try to acquire a token for RPM limiting.
    ///
    /// Returns Ok(result) with allowed=true if token acquired.
    /// Returns Ok(result) with allowed=false if rate limited.
    pub async fn acquire_rpm(
        &self,
        entity_type: &str,
        entity_id: &str,
        config: &BucketConfig,
    ) -> Result<BucketResult, OrthicError> {
        self.acquire(entity_type, entity_id, config, 1.0).await
    }

    /// Try to acquire tokens for TPM limiting.
    ///
    /// Used for non-streaming requests where token count is known upfront.
    pub async fn acquire_tpm(
        &self,
        entity_type: &str,
        entity_id: &str,
        config: &BucketConfig,
        tokens: i32,
    ) -> Result<BucketResult, OrthicError> {
        self.acquire(entity_type, entity_id, config, tokens as f64)
            .await
    }

    /// Internal acquire implementation.
    async fn acquire(
        &self,
        entity_type: &str,
        entity_id: &str,
        config: &BucketConfig,
        requested: f64,
    ) -> Result<BucketResult, OrthicError> {
        let key = redis_keys::quota::bucket(entity_type, entity_id);
        let now = Self::now_millis();

        let mut conn = self.redis.clone();

        let script = Script::new(TOKEN_BUCKET_SCRIPT);
        let result: (i64, f64) = script
            .key(&key)
            .arg(now)
            .arg(config.rate)
            .arg(config.capacity)
            .arg(requested)
            .invoke_async(&mut conn)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

        Ok(BucketResult {
            allowed: result.0 == 1,
            remaining: result.1,
        })
    }

    /// Get current bucket state without consuming.
    pub async fn peek(
        &self,
        entity_type: &str,
        entity_id: &str,
        config: &BucketConfig,
    ) -> Result<f64, OrthicError> {
        let key = redis_keys::quota::bucket(entity_type, entity_id);
        let now = Self::now_millis();

        let mut conn = self.redis.clone();

        // Get current state
        let result: (Option<f64>, Option<i64>) = redis::cmd("HMGET")
            .arg(&key)
            .arg("tokens")
            .arg("last_time")
            .query_async(&mut conn)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

        let tokens = result.0.unwrap_or(config.capacity);
        let last_time = result.1.unwrap_or(now);

        // Calculate current tokens with refill
        let elapsed = (now - last_time).max(0) as f64;
        let refill = elapsed * config.rate / 1000.0;
        let current = (tokens + refill).min(config.capacity);

        Ok(current)
    }

    fn now_millis() -> i64 {
        use std::time::SystemTime;
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bucket_config_from_rpm() {
        let config = BucketConfig::from_rpm(60);
        assert!((config.rate - 1.0).abs() < 0.01); // 1 token/sec
        assert!((config.capacity - 10.0).abs() < 0.01); // 10 token burst
    }

    #[test]
    fn test_bucket_config_from_rpm_small() {
        let config = BucketConfig::from_rpm(6);
        assert!((config.rate - 0.1).abs() < 0.01);
        assert!((config.capacity - 1.0).abs() < 0.01); // min capacity is 1
    }

    #[test]
    fn test_bucket_config_from_rpm_zero() {
        let config = BucketConfig::from_rpm(0);
        assert!((config.rate - 0.0).abs() < 0.01);
        assert!((config.capacity - 0.0).abs() < 0.01); // RPM=0 means no requests allowed
    }

    #[test]
    fn test_bucket_config_from_rpm_large() {
        let config = BucketConfig::from_rpm(6000);
        assert!((config.rate - 100.0).abs() < 0.01); // 6000/60 = 100 tokens/sec
        assert!((config.capacity - 1000.0).abs() < 0.01); // 6000/6 = 1000 burst
    }

    #[test]
    fn test_bucket_config_from_tpm() {
        let config = BucketConfig::from_tpm(60000);
        assert!((config.rate - 1000.0).abs() < 0.01); // 60000/60 = 1000 tokens/sec
        assert!((config.capacity - 10000.0).abs() < 0.01); // 60000/6 = 10000 burst
    }

    #[test]
    fn test_bucket_config_from_tpm_small() {
        let config = BucketConfig::from_tpm(3);
        assert!((config.rate - 0.05).abs() < 0.01);
        assert!((config.capacity - 1.0).abs() < 0.01); // min capacity is 1
    }

    #[test]
    fn test_bucket_result_allowed() {
        let result = BucketResult {
            allowed: true,
            remaining: 9.0,
        };
        assert!(result.allowed);
        assert!((result.remaining - 9.0).abs() < 0.01);
    }

    #[test]
    fn test_bucket_result_denied() {
        let result = BucketResult {
            allowed: false,
            remaining: 0.0,
        };
        assert!(!result.allowed);
        assert!((result.remaining - 0.0).abs() < 0.01);
    }

    #[test]
    fn test_bucket_config_rate_proportional_to_rpm() {
        let config_low = BucketConfig::from_rpm(60);
        let config_high = BucketConfig::from_rpm(600);
        // rate should be 10x higher for 10x RPM
        assert!((config_high.rate / config_low.rate - 10.0).abs() < 0.01);
    }

    #[test]
    fn test_bucket_config_capacity_proportional_to_rpm() {
        let config_low = BucketConfig::from_rpm(60);
        let config_high = BucketConfig::from_rpm(600);
        // capacity should be 10x higher for 10x RPM
        assert!((config_high.capacity / config_low.capacity - 10.0).abs() < 0.01);
    }
}
