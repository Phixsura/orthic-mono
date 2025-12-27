//! Redis-based quota counter with atomic operations.
//!
//! Key structure defined in `orthic_common::redis_keys::quota`.

use chrono::Utc;
use orthic_common::{redis_keys, ErrorCode, OrthicError};
use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Script};

/// Lua script for atomic check-then-increment.
/// This prevents rejected requests from being counted against the quota.
/// Returns: [new_value, was_allowed (1 or 0)]
const CHECK_AND_INCREMENT_SCRIPT: &str = r#"
local current = tonumber(redis.call('GET', KEYS[1]) or '0')
local limit = tonumber(ARGV[1])
local increment = tonumber(ARGV[2])
local expire = tonumber(ARGV[3])

if current >= limit then
    return {current, 0}
end

local new_val = redis.call('INCRBY', KEYS[1], increment)
if expire > 0 and new_val == increment then
    redis.call('EXPIRE', KEYS[1], expire)
end

return {new_val, 1}
"#;

/// Entity type for quota tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityType {
    ApiKey,
    Endpoint,
}

impl EntityType {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ApiKey => "key",
            Self::Endpoint => "ep",
        }
    }
}

/// Quota check result.
#[derive(Debug, Clone)]
pub struct QuotaCheckResult {
    pub allowed: bool,
    pub rpm_current: Option<i64>,
    pub rpm_limit: Option<i64>,
    pub tpm_current: Option<i64>,
    pub tpm_limit: Option<i64>,
    pub rpd_current: Option<i64>,
    pub rpd_limit: Option<i64>,
    pub tpd_current: Option<i64>,
    pub tpd_limit: Option<i64>,
}

/// Quota limits for an entity.
#[derive(Debug, Clone, Default)]
pub struct QuotaLimits {
    pub rpm: Option<i32>,
    pub tpm: Option<i32>,
    pub rpd: Option<i32>,
    pub tpd: Option<i64>,
    pub tpm_monthly: Option<i64>,
}

/// Redis-based quota counter.
#[derive(Clone)]
pub struct QuotaCounter {
    redis: ConnectionManager,
}

impl QuotaCounter {
    /// Create a new quota counter with an existing connection.
    pub fn new(redis: ConnectionManager) -> Self {
        Self { redis }
    }

    /// Connect to Redis and create a quota counter.
    pub async fn connect(redis_url: &str) -> Result<Self, OrthicError> {
        let conn = create_redis_connection(redis_url).await?;
        Ok(Self::new(conn))
    }

    /// Check if request is allowed (RPM check only, before processing).
    /// Uses atomic check-then-increment to prevent rejected requests from
    /// being counted against the quota.
    /// Returns current RPM count after increment (only if allowed).
    pub async fn check_request(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        rpm_limit: Option<i32>,
    ) -> Result<i64, OrthicError> {
        let limit = match rpm_limit {
            Some(l) => l as i64,
            None => return Ok(0), // No limit set
        };

        let now = Utc::now();
        let bucket = now.format("%Y%m%d%H%M").to_string();
        let minute_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &bucket);

        let mut conn = self.redis.clone();

        // Use Lua script for atomic check-then-increment
        // This prevents rejected requests from being counted against quota
        let script = Script::new(CHECK_AND_INCREMENT_SCRIPT);
        let result: (i64, i64) = script
            .key(&minute_key)
            .arg(limit) // ARGV[1]: limit
            .arg(1) // ARGV[2]: increment amount
            .arg(120) // ARGV[3]: expire time (2 minutes)
            .invoke_async(&mut conn)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

        let (current, allowed) = result;

        if allowed == 0 {
            return Err(OrthicError::new(
                ErrorCode::RATE_LIMITED,
                format!("rpm limit {} exceeded, current {}", limit, current),
            ));
        }

        Ok(current)
    }

    /// Record tokens after response is complete.
    /// Checks TPM, RPD, TPD, and monthly limits.
    pub async fn record_tokens(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        tokens: i32,
        limits: &QuotaLimits,
    ) -> Result<(), OrthicError> {
        let now = Utc::now();
        let mut conn = self.redis.clone();

        // TPM check
        if let Some(tpm_limit) = limits.tpm {
            let bucket = now.format("%Y%m%d%H%M").to_string();
            let minute_key = redis_keys::quota::tpm(entity_type.as_str(), entity_id, &bucket);

            let current: i64 = conn
                .incr(&minute_key, tokens as i64)
                .await
                .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            if current == tokens as i64 {
                let _: () = conn
                    .expire(&minute_key, 120)
                    .await
                    .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            }

            if current > tpm_limit as i64 {
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!("tpm limit {} exceeded, current {}", tpm_limit, current),
                ));
            }
        }

        // RPD check
        if let Some(rpd_limit) = limits.rpd {
            let bucket = now.format("%Y%m%d").to_string();
            let day_key = redis_keys::quota::rpd(entity_type.as_str(), entity_id, &bucket);

            let current: i64 = conn
                .incr(&day_key, 1)
                .await
                .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            if current == 1 {
                // Expire at end of day + 1 hour buffer
                let _: () = conn
                    .expire(&day_key, 90000)
                    .await
                    .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            }

            if current > rpd_limit as i64 {
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!("rpd limit {} exceeded, current {}", rpd_limit, current),
                ));
            }
        }

        // TPD check
        if let Some(tpd_limit) = limits.tpd {
            let bucket = now.format("%Y%m%d").to_string();
            let day_key = redis_keys::quota::tpd(entity_type.as_str(), entity_id, &bucket);

            let current: i64 = conn
                .incr(&day_key, tokens as i64)
                .await
                .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            if current == tokens as i64 {
                let _: () = conn
                    .expire(&day_key, 90000)
                    .await
                    .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            }

            if current > tpd_limit {
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!("tpd limit {} exceeded, current {}", tpd_limit, current),
                ));
            }
        }

        // Monthly TPM check
        if let Some(monthly_limit) = limits.tpm_monthly {
            let bucket = now.format("%Y%m").to_string();
            let month_key =
                redis_keys::quota::tpm_monthly(entity_type.as_str(), entity_id, &bucket);

            let current: i64 = conn
                .incr(&month_key, tokens as i64)
                .await
                .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            if current == tokens as i64 {
                // Expire after 35 days
                let _: () = conn
                    .expire(&month_key, 3024000)
                    .await
                    .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
            }

            if current > monthly_limit {
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!(
                        "monthly token limit {} exceeded, current {}",
                        monthly_limit, current
                    ),
                ));
            }
        }

        Ok(())
    }

    /// Get current usage for an entity.
    pub async fn get_usage(
        &self,
        entity_type: EntityType,
        entity_id: &str,
    ) -> Result<QuotaCheckResult, OrthicError> {
        let now = Utc::now();
        let mut conn = self.redis.clone();

        let minute_bucket = now.format("%Y%m%d%H%M").to_string();
        let day_bucket = now.format("%Y%m%d").to_string();

        let rpm_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &minute_bucket);
        let tpm_key = redis_keys::quota::tpm(entity_type.as_str(), entity_id, &minute_bucket);
        let rpd_key = redis_keys::quota::rpd(entity_type.as_str(), entity_id, &day_bucket);
        let tpd_key = redis_keys::quota::tpd(entity_type.as_str(), entity_id, &day_bucket);

        let rpm_current: Option<i64> = conn.get(&rpm_key).await.ok();
        let tpm_current: Option<i64> = conn.get(&tpm_key).await.ok();
        let rpd_current: Option<i64> = conn.get(&rpd_key).await.ok();
        let tpd_current: Option<i64> = conn.get(&tpd_key).await.ok();

        Ok(QuotaCheckResult {
            allowed: true,
            rpm_current,
            rpm_limit: None,
            tpm_current,
            tpm_limit: None,
            rpd_current,
            rpd_limit: None,
            tpd_current,
            tpd_limit: None,
        })
    }

    /// Decrement RPM counter (for rollback on error).
    pub async fn rollback_request(
        &self,
        entity_type: EntityType,
        entity_id: &str,
    ) -> Result<(), OrthicError> {
        let now = Utc::now();
        let bucket = now.format("%Y%m%d%H%M").to_string();
        let minute_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &bucket);

        let mut conn = self.redis.clone();
        let _: () = conn
            .decr(&minute_key, 1)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        Ok(())
    }

    /// Check if a retry is allowed (without incrementing counters).
    /// Used by hooks layer to decide whether to retry a failed request.
    pub async fn retry_allowed(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        rpm_limit: Option<i32>,
    ) -> bool {
        let limit = match rpm_limit {
            Some(l) => l as i64,
            None => return true, // No limit set, always allow
        };

        let now = Utc::now();
        let bucket = now.format("%Y%m%d%H%M").to_string();
        let minute_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &bucket);

        let mut conn = self.redis.clone();
        let current: i64 = conn.get(&minute_key).await.unwrap_or(0);

        // Allow retry if current count is below limit
        current < limit
    }
}

/// Create Redis connection manager.
pub async fn create_redis_connection(redis_url: &str) -> Result<ConnectionManager, OrthicError> {
    let client = redis::Client::open(redis_url)
        .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
    ConnectionManager::new(client)
        .await
        .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))
}
