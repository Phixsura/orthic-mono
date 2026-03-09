//! Redis-based quota counter with atomic operations.
//!
//! Key structure defined in `orthic_common::redis_keys::quota`.
//!
//! # Timezone Support
//!
//! Quota buckets are computed based on the configured region timezone.
//! This ensures quota resets at midnight in the user's local time.

use chrono::Utc;
use chrono_tz::Tz;
use orthic_common::{redis_keys, ErrorCode, OrthicError};
use orthic_telemetry::{debug_, warn_};
use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Script};
use std::time::Duration;

/// Timeout for individual Redis commands. Fail-closed: if Redis is slow,
/// quota checks fail rather than allowing unlimited requests through.
const REDIS_COMMAND_TIMEOUT: Duration = Duration::from_secs(2);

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

/// Lua script for atomic check-then-increment for token/request counters.
/// Checks if adding `increment` would exceed the limit BEFORE incrementing.
/// Sets TTL only on first write (when new_val == increment).
/// Returns: [new_value, was_allowed (1 or 0)]
const CHECK_AND_INCREMENT_TOKENS_SCRIPT: &str = r#"
local current = tonumber(redis.call('GET', KEYS[1]) or '0')
local limit = tonumber(ARGV[1])
local increment = tonumber(ARGV[2])
local expire = tonumber(ARGV[3])

if current + increment > limit then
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
    Route,
    /// Workspace-level quota (aggregates all routes and API keys)
    Workspace,
    /// IP address-level quota (for DDoS protection)
    IpAddress,
    /// Provider Key-level quota (per-key rate limits)
    ProviderKey,
}

impl EntityType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ApiKey => "key",
            Self::Endpoint => "ep",
            Self::Route => "rt",
            Self::Workspace => "ws",
            Self::IpAddress => "ip",
            Self::ProviderKey => "pk",
        }
    }

    /// Get a human-readable name for error messages
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::ApiKey => "api_key",
            Self::Endpoint => "endpoint",
            Self::Route => "route",
            Self::Workspace => "workspace",
            Self::IpAddress => "ip",
            Self::ProviderKey => "provider_key",
        }
    }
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
    /// Region timezone for bucket calculation (e.g., "Asia/Shanghai", "UTC").
    timezone: Tz,
}

impl QuotaCounter {
    /// Create a new quota counter with an existing connection.
    pub fn new(redis: ConnectionManager) -> Self {
        Self {
            redis,
            timezone: Tz::UTC,
        }
    }

    /// Create a new quota counter with a specific timezone.
    pub fn with_timezone(redis: ConnectionManager, timezone: &str) -> Self {
        let tz = timezone.parse().unwrap_or(Tz::UTC);
        Self {
            redis,
            timezone: tz,
        }
    }

    /// Connect to Redis and create a quota counter.
    pub async fn connect(redis_url: &str) -> Result<Self, OrthicError> {
        let conn = create_redis_connection(redis_url).await?;
        Ok(Self::new(conn))
    }

    /// Connect to Redis with a specific timezone.
    pub async fn connect_with_timezone(
        redis_url: &str,
        timezone: &str,
    ) -> Result<Self, OrthicError> {
        let conn = create_redis_connection(redis_url).await?;
        Ok(Self::with_timezone(conn, timezone))
    }

    /// Get the current time in the configured timezone.
    fn now_in_timezone(&self) -> chrono::DateTime<Tz> {
        Utc::now().with_timezone(&self.timezone)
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

        let now = self.now_in_timezone();
        let bucket = now.format("%Y%m%d%H%M").to_string();
        let minute_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &bucket);

        let mut conn = self.redis.clone();

        // Use Lua script for atomic check-then-increment
        // This prevents rejected requests from being counted against quota
        let script = Script::new(CHECK_AND_INCREMENT_SCRIPT);
        let result: (i64, i64) = tokio::time::timeout(
            REDIS_COMMAND_TIMEOUT,
            script
                .key(&minute_key)
                .arg(limit) // ARGV[1]: limit
                .arg(1) // ARGV[2]: increment amount
                .arg(120) // ARGV[3]: expire time (2 minutes)
                .invoke_async(&mut conn),
        )
        .await
        .map_err(|_| OrthicError::new(ErrorCode::CACHE, "redis command timed out (quota check)"))?
        .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

        let (current, allowed) = result;

        if allowed == 0 {
            warn_!(entity_type = ?entity_type, entity_id = %entity_id, current = current, limit = limit, "RPM limit exceeded");
            return Err(OrthicError::new(
                ErrorCode::RATE_LIMITED,
                format!("rpm limit {} exceeded, current {}", limit, current),
            ));
        }

        debug_!(entity_type = ?entity_type, entity_id = %entity_id, current = current, limit = limit, "RPM check passed");
        Ok(current)
    }

    /// Record tokens after response is complete.
    /// Checks TPM, RPD, TPD, and monthly limits.
    ///
    /// # Security
    /// Negative token values are rejected to prevent quota reset attacks.
    pub async fn record_tokens(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        tokens: i32,
        limits: &QuotaLimits,
    ) -> Result<(), OrthicError> {
        // SECURITY: Reject negative tokens to prevent quota counter manipulation
        if tokens < 0 {
            warn_!(entity_type = ?entity_type, entity_id = %entity_id, tokens = tokens,
                   "Attempted to record negative tokens - blocked");
            return Err(OrthicError::new(
                ErrorCode::INVALID_PARAM,
                "token count cannot be negative",
            ));
        }

        let now = self.now_in_timezone();
        let mut conn = self.redis.clone();
        let script = Script::new(CHECK_AND_INCREMENT_TOKENS_SCRIPT);

        // TPM check (atomic check-then-increment)
        if let Some(tpm_limit) = limits.tpm {
            let bucket = now.format("%Y%m%d%H%M").to_string();
            let minute_key = redis_keys::quota::tpm(entity_type.as_str(), entity_id, &bucket);

            let result: (i64, i64) = tokio::time::timeout(
                REDIS_COMMAND_TIMEOUT,
                script
                    .key(&minute_key)
                    .arg(tpm_limit as i64) // limit
                    .arg(tokens as i64)    // increment
                    .arg(120)              // expire time
                    .invoke_async(&mut conn),
            )
            .await
            .map_err(|_| OrthicError::new(ErrorCode::CACHE, "redis command timed out (tpm check)"))?
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

            let (current, allowed) = result;
            if allowed == 0 {
                warn_!(entity_type = ?entity_type, entity_id = %entity_id, current = current, limit = tpm_limit, "TPM limit exceeded");
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!("tpm limit {} exceeded, current {}", tpm_limit, current),
                ));
            }
        }

        // RPD check (atomic check-then-increment)
        if let Some(rpd_limit) = limits.rpd {
            let bucket = now.format("%Y%m%d").to_string();
            let day_key = redis_keys::quota::rpd(entity_type.as_str(), entity_id, &bucket);

            let result: (i64, i64) = tokio::time::timeout(
                REDIS_COMMAND_TIMEOUT,
                script
                    .key(&day_key)
                    .arg(rpd_limit as i64) // limit
                    .arg(1)                // increment (1 request)
                    .arg(90000)            // expire time (25 hours)
                    .invoke_async(&mut conn),
            )
            .await
            .map_err(|_| OrthicError::new(ErrorCode::CACHE, "redis command timed out (rpd check)"))?
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

            let (current, allowed) = result;
            if allowed == 0 {
                warn_!(entity_type = ?entity_type, entity_id = %entity_id, current = current, limit = rpd_limit, "RPD limit exceeded");
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!("rpd limit {} exceeded, current {}", rpd_limit, current),
                ));
            }
        }

        // TPD check (atomic check-then-increment)
        if let Some(tpd_limit) = limits.tpd {
            let bucket = now.format("%Y%m%d").to_string();
            let day_key = redis_keys::quota::tpd(entity_type.as_str(), entity_id, &bucket);

            let result: (i64, i64) = tokio::time::timeout(
                REDIS_COMMAND_TIMEOUT,
                script
                    .key(&day_key)
                    .arg(tpd_limit)        // limit
                    .arg(tokens as i64)    // increment
                    .arg(90000)            // expire time (25 hours)
                    .invoke_async(&mut conn),
            )
            .await
            .map_err(|_| OrthicError::new(ErrorCode::CACHE, "redis command timed out (tpd check)"))?
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

            let (current, allowed) = result;
            if allowed == 0 {
                warn_!(entity_type = ?entity_type, entity_id = %entity_id, current = current, limit = tpd_limit, "TPD limit exceeded");
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!("tpd limit {} exceeded, current {}", tpd_limit, current),
                ));
            }
        }

        // Monthly TPM check (atomic check-then-increment)
        if let Some(monthly_limit) = limits.tpm_monthly {
            let bucket = now.format("%Y%m").to_string();
            let month_key =
                redis_keys::quota::tpm_monthly(entity_type.as_str(), entity_id, &bucket);

            let result: (i64, i64) = tokio::time::timeout(
                REDIS_COMMAND_TIMEOUT,
                script
                    .key(&month_key)
                    .arg(monthly_limit)    // limit
                    .arg(tokens as i64)    // increment
                    .arg(3024000)          // expire time (35 days)
                    .invoke_async(&mut conn),
            )
            .await
            .map_err(|_| OrthicError::new(ErrorCode::CACHE, "redis command timed out (monthly check)"))?
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

            let (current, allowed) = result;
            if allowed == 0 {
                warn_!(entity_type = ?entity_type, entity_id = %entity_id, current = current, limit = monthly_limit, "Monthly token limit exceeded");
                return Err(OrthicError::new(
                    ErrorCode::QUOTA_EXCEEDED,
                    format!(
                        "monthly token limit {} exceeded, current {}",
                        monthly_limit, current
                    ),
                ));
            }
        }

        debug_!(entity_type = ?entity_type, entity_id = %entity_id, tokens = tokens, "Token usage recorded");
        Ok(())
    }

    /// Decrement RPM counter (for rollback on error).
    pub async fn rollback_request(
        &self,
        entity_type: EntityType,
        entity_id: &str,
    ) -> Result<(), OrthicError> {
        let now = self.now_in_timezone();
        let bucket = now.format("%Y%m%d%H%M").to_string();
        let minute_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &bucket);

        let mut conn = self.redis.clone();
        let _: () = tokio::time::timeout(REDIS_COMMAND_TIMEOUT, conn.decr(&minute_key, 1))
            .await
            .map_err(|_| {
                OrthicError::new(ErrorCode::CACHE, "redis command timed out (rollback)")
            })?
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

        let now = self.now_in_timezone();
        let bucket = now.format("%Y%m%d%H%M").to_string();
        let minute_key = redis_keys::quota::rpm(entity_type.as_str(), entity_id, &bucket);

        let mut conn = self.redis.clone();
        let current: i64 =
            match tokio::time::timeout(REDIS_COMMAND_TIMEOUT, conn.get(&minute_key)).await {
                Ok(Ok(val)) => val,
                _ => return false, // Fail-closed: deny retry on timeout or error
            };

        // Allow retry if current count is below limit
        current < limit
    }

    /// Get the configured timezone.
    pub fn timezone(&self) -> &Tz {
        &self.timezone
    }
}

/// Create Redis connection manager.
///
/// Establishes an async connection to Redis using the provided URL.
pub async fn create_redis_connection(redis_url: &str) -> Result<ConnectionManager, OrthicError> {
    let client = redis::Client::open(redis_url)
        .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
    ConnectionManager::new(client)
        .await
        .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_type_as_str() {
        assert_eq!(EntityType::ApiKey.as_str(), "key");
        assert_eq!(EntityType::Endpoint.as_str(), "ep");
        assert_eq!(EntityType::Route.as_str(), "rt");
        assert_eq!(EntityType::Workspace.as_str(), "ws");
        assert_eq!(EntityType::IpAddress.as_str(), "ip");
        assert_eq!(EntityType::ProviderKey.as_str(), "pk");
    }

    #[test]
    fn test_entity_type_display_name() {
        assert_eq!(EntityType::ApiKey.display_name(), "api_key");
        assert_eq!(EntityType::Endpoint.display_name(), "endpoint");
        assert_eq!(EntityType::Route.display_name(), "route");
        assert_eq!(EntityType::Workspace.display_name(), "workspace");
        assert_eq!(EntityType::IpAddress.display_name(), "ip");
        assert_eq!(EntityType::ProviderKey.display_name(), "provider_key");
    }

    #[test]
    fn test_entity_type_equality() {
        assert_eq!(EntityType::ApiKey, EntityType::ApiKey);
        assert_ne!(EntityType::ApiKey, EntityType::Route);
    }

    #[test]
    fn test_entity_type_clone() {
        let entity = EntityType::Workspace;
        let cloned = entity;
        assert_eq!(entity, cloned);
    }

    #[test]
    fn test_quota_limits_default() {
        let limits = QuotaLimits::default();
        assert!(limits.rpm.is_none());
        assert!(limits.tpm.is_none());
        assert!(limits.rpd.is_none());
        assert!(limits.tpd.is_none());
        assert!(limits.tpm_monthly.is_none());
    }

    #[test]
    fn test_quota_limits_with_values() {
        let limits = QuotaLimits {
            rpm: Some(100),
            tpm: Some(10000),
            rpd: Some(1000),
            tpd: Some(100000),
            tpm_monthly: Some(1000000),
        };
        assert_eq!(limits.rpm, Some(100));
        assert_eq!(limits.tpm, Some(10000));
        assert_eq!(limits.rpd, Some(1000));
        assert_eq!(limits.tpd, Some(100000));
        assert_eq!(limits.tpm_monthly, Some(1000000));
    }

    #[test]
    fn test_quota_limits_partial() {
        let limits = QuotaLimits {
            rpm: Some(60),
            tpm: None,
            rpd: None,
            tpd: None,
            tpm_monthly: None,
        };
        assert_eq!(limits.rpm, Some(60));
        assert!(limits.tpm.is_none());
    }

    #[test]
    fn test_entity_type_all_variants_unique() {
        let variants = [
            EntityType::ApiKey,
            EntityType::Endpoint,
            EntityType::Route,
            EntityType::Workspace,
            EntityType::IpAddress,
            EntityType::ProviderKey,
        ];
        // Check all as_str values are unique
        let mut strs: Vec<&str> = variants.iter().map(|v| v.as_str()).collect();
        strs.sort();
        strs.dedup();
        assert_eq!(strs.len(), variants.len());
    }
}
