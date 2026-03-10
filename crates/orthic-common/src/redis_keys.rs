//! Redis key constants and builders.
//!
//! Centralized management of all Redis keys used across the Orthic platform.
//! This ensures consistency and makes it easy to change key prefixes.

/// Root prefix for all Orthic Redis keys.
pub const PREFIX: &str = "orthic";

/// Cache-related keys.
pub mod cache {
    /// Pub/Sub channel for cache invalidation.
    pub const INVALIDATION_CHANNEL: &str = "orthic:cache:invalidate";
}

/// Quota-related keys.
///
/// Key structure:
/// - `orthic:quota:rpm:{entity_type}:{entity_id}:{minute}` - Requests per minute
/// - `orthic:quota:tpm:{entity_type}:{entity_id}:{minute}` - Tokens per minute
/// - `orthic:quota:rpd:{entity_type}:{entity_id}:{day}` - Requests per day
/// - `orthic:quota:tpd:{entity_type}:{entity_id}:{day}` - Tokens per day
/// - `orthic:quota:tpm_monthly:{entity_type}:{entity_id}:{month}` - Tokens per month
pub mod quota {
    /// Prefix for all quota keys.
    pub const PREFIX: &str = "orthic:quota";

    /// Requests per minute prefix.
    pub const RPM: &str = "orthic:quota:rpm";

    /// Tokens per minute prefix.
    pub const TPM: &str = "orthic:quota:tpm";

    /// Requests per day prefix.
    pub const RPD: &str = "orthic:quota:rpd";

    /// Tokens per day prefix.
    pub const TPD: &str = "orthic:quota:tpd";

    /// Monthly token usage prefix.
    pub const TPM_MONTHLY: &str = "orthic:quota:tpm_monthly";

    /// Token bucket prefix.
    pub const BUCKET: &str = "orthic:quota:bucket";

    /// Build token bucket key (no time bucket, state is continuous).
    #[inline]
    pub fn bucket(entity_type: &str, entity_id: &str) -> String {
        format!("{}:{}:{}", BUCKET, entity_type, entity_id)
    }

    /// Build a quota key with the given prefix, entity type, entity ID, and time bucket.
    ///
    /// # Arguments
    /// * `prefix` - The quota type prefix (e.g., `quota::RPM`)
    /// * `entity_type` - The entity type string (e.g., "key" or "ep")
    /// * `entity_id` - The entity ID
    /// * `bucket` - The time bucket (formatted timestamp)
    ///
    /// # Example
    /// ```
    /// use orthic_common::redis_keys::quota;
    /// let key = quota::key(quota::RPM, "key", "abc123", "202401011200");
    /// assert_eq!(key, "orthic:quota:rpm:key:abc123:202401011200");
    /// ```
    #[inline]
    pub fn key(prefix: &str, entity_type: &str, entity_id: &str, bucket: &str) -> String {
        format!("{}:{}:{}:{}", prefix, entity_type, entity_id, bucket)
    }

    /// Build RPM key.
    #[inline]
    pub fn rpm(entity_type: &str, entity_id: &str, bucket: &str) -> String {
        key(RPM, entity_type, entity_id, bucket)
    }

    /// Build TPM key.
    #[inline]
    pub fn tpm(entity_type: &str, entity_id: &str, bucket: &str) -> String {
        key(TPM, entity_type, entity_id, bucket)
    }

    /// Build RPD key.
    #[inline]
    pub fn rpd(entity_type: &str, entity_id: &str, bucket: &str) -> String {
        key(RPD, entity_type, entity_id, bucket)
    }

    /// Build TPD key.
    #[inline]
    pub fn tpd(entity_type: &str, entity_id: &str, bucket: &str) -> String {
        key(TPD, entity_type, entity_id, bucket)
    }

    /// Build monthly TPM key.
    #[inline]
    pub fn tpm_monthly(entity_type: &str, entity_id: &str, bucket: &str) -> String {
        key(TPM_MONTHLY, entity_type, entity_id, bucket)
    }
}

/// Budget tracking keys.
///
/// Key structure:
/// - `orthic:budget:daily:{workspace_id}:{day}` - Daily spend (micro_cents)
/// - `orthic:budget:monthly:{workspace_id}:{month}` - Monthly spend (micro_cents)
pub mod budget {
    /// Prefix for all budget keys.
    pub const PREFIX: &str = "orthic:budget";

    /// Daily budget prefix.
    pub const DAILY: &str = "orthic:budget:daily";

    /// Monthly budget prefix.
    pub const MONTHLY: &str = "orthic:budget:monthly";

    /// Build daily budget key.
    ///
    /// # Example
    /// ```
    /// use orthic_common::redis_keys::budget;
    /// let key = budget::daily("ws_123", "20240101");
    /// assert_eq!(key, "orthic:budget:daily:ws_123:20240101");
    /// ```
    #[inline]
    pub fn daily(workspace_id: &str, day: &str) -> String {
        format!("{}:{}:{}", DAILY, workspace_id, day)
    }

    /// Build monthly budget key.
    ///
    /// # Example
    /// ```
    /// use orthic_common::redis_keys::budget;
    /// let key = budget::monthly("ws_123", "202401");
    /// assert_eq!(key, "orthic:budget:monthly:ws_123:202401");
    /// ```
    #[inline]
    pub fn monthly(workspace_id: &str, month: &str) -> String {
        format!("{}:{}:{}", MONTHLY, workspace_id, month)
    }
}

/// Rate limiting keys.
pub mod ratelimit {
    /// Prefix for rate limit keys.
    pub const PREFIX: &str = "orthic:ratelimit";

    /// Sliding window rate limit prefix.
    pub const SLIDING_WINDOW: &str = "orthic:ratelimit:sw";

    /// Build sliding window key.
    #[cfg(test)]
    #[inline]
    pub fn sliding_window(key: &str, window_start: u64) -> String {
        format!("{}:{}:{}", SLIDING_WINDOW, key, window_start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_keys() {
        assert_eq!(cache::INVALIDATION_CHANNEL, "orthic:cache:invalidate");
    }

    #[test]
    fn test_quota_prefixes() {
        assert_eq!(quota::RPM, "orthic:quota:rpm");
        assert_eq!(quota::TPM, "orthic:quota:tpm");
        assert_eq!(quota::RPD, "orthic:quota:rpd");
        assert_eq!(quota::TPD, "orthic:quota:tpd");
        assert_eq!(quota::TPM_MONTHLY, "orthic:quota:tpm_monthly");
    }

    #[test]
    fn test_quota_key_builders() {
        let key = quota::rpm("key", "abc123", "202401011200");
        assert_eq!(key, "orthic:quota:rpm:key:abc123:202401011200");

        let key = quota::tpm("ep", "ep123", "202401011200");
        assert_eq!(key, "orthic:quota:tpm:ep:ep123:202401011200");

        let key = quota::rpd("key", "abc123", "20240101");
        assert_eq!(key, "orthic:quota:rpd:key:abc123:20240101");

        let key = quota::tpd("ep", "ep123", "20240101");
        assert_eq!(key, "orthic:quota:tpd:ep:ep123:20240101");

        let key = quota::tpm_monthly("key", "abc123", "202401");
        assert_eq!(key, "orthic:quota:tpm_monthly:key:abc123:202401");
    }

    #[test]
    fn test_ratelimit_keys() {
        let key = ratelimit::sliding_window("user:123", 1000);
        assert_eq!(key, "orthic:ratelimit:sw:user:123:1000");
    }

    #[test]
    fn test_budget_keys() {
        let key = budget::daily("ws_123", "20240101");
        assert_eq!(key, "orthic:budget:daily:ws_123:20240101");

        let key = budget::monthly("ws_123", "202401");
        assert_eq!(key, "orthic:budget:monthly:ws_123:202401");
    }
}
