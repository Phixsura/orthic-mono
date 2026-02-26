//! Claims refresh service for handling JWT claims staleness.
//!
//! Implements a layered approach to handle stale JWT claims without relying on short token lifetimes:
//!
//! ## Layer 1: Token Version (User-Level Invalidation)
//! - Stored per user in Redis as `claims:version:{user_id}`
//! - Included in JWT as `claims_version` claim
//! - Incremented when major permission changes occur (role change, org removal, etc.)
//! - Fast O(1) Redis lookup per request
//!
//! ## Layer 2: Claims Refresh Flag (Fine-Grained Updates)
//! - Stored per user in Redis as `claims:refresh:{user_id}`
//! - Set when permissions change to signal client should refresh tokens
//! - Client receives 401 with `X-Token-Refresh-Required: true` header
//! - Cleared after successful token refresh
//!
//! ## Layer 3: Permission Cache (Real-Time Permissions)
//! - Detailed permissions stored in Redis hash `permissions:{user_id}:{org_id}`
//! - 60-second TTL to bound staleness
//! - JWT contains only identity claims; permissions fetched at request time
//!
//! ## Security Properties
//! - Zero staleness for revocation (via existing token blacklist)
//! - Zero staleness for user-level invalidation (via token version)
//! - Bounded staleness (60s) for permission changes (via refresh flag + cache)
//! - Minimal latency (single Redis lookup for version check)
//!
//! ## Usage
//!
//! ```ignore
//! // When user's permissions change:
//! claims_refresh.flag_claims_refresh(user_id).await?;
//!
//! // When user's membership is revoked:
//! claims_refresh.increment_token_version(user_id).await?;
//!
//! // In auth middleware:
//! if !claims_refresh.validate_token_version(user_id, jwt_version).await? {
//!     return Err(AuthError::TokenVersionMismatch);
//! }
//! if claims_refresh.needs_refresh(user_id).await? {
//!     // Return 401 with refresh hint header
//! }
//! ```
//!
//! ## References
//! - RFC 7662: OAuth 2.0 Token Introspection
//! - RFC 8725: JWT Best Current Practices
//! - Curity JWT Best Practices

use async_trait::async_trait;
use orthic_telemetry::warn_;
#[cfg(feature = "redis")]
use orthic_telemetry::{debug_, info_};
use std::time::Duration;

use crate::error::AuthError;

/// Default TTL for token version (same as max JWT lifetime).
#[cfg(feature = "redis")]
const TOKEN_VERSION_TTL: Duration = Duration::from_secs(30 * 24 * 60 * 60); // 30 days

/// Default TTL for claims refresh flag.
#[cfg(feature = "redis")]
const REFRESH_FLAG_TTL: Duration = Duration::from_secs(24 * 60 * 60); // 24 hours

/// Default TTL for permission cache.
const PERMISSION_CACHE_TTL: Duration = Duration::from_secs(60); // 60 seconds

/// Claims refresh service trait for handling JWT claims staleness.
#[async_trait]
pub trait ClaimsRefreshService: Send + Sync {
    // ========== Layer 1: Token Version ==========

    /// Get current token version for a user.
    /// Returns 0 if no version is set.
    async fn get_token_version(&self, user_id: &str) -> Result<i64, AuthError>;

    /// Increment token version for a user.
    /// This invalidates ALL tokens issued with lower versions.
    /// Use for: user removal from org, role demotion, security-critical changes.
    async fn increment_token_version(&self, user_id: &str) -> Result<i64, AuthError>;

    /// Validate that a token's version is current.
    /// Returns false if token is stale and should be rejected.
    async fn validate_token_version(
        &self,
        user_id: &str,
        token_version: i64,
    ) -> Result<bool, AuthError>;

    // ========== Layer 2: Claims Refresh Flag ==========

    /// Set flag indicating user needs to refresh their tokens.
    /// Use for: permission updates, role changes, settings changes.
    async fn flag_claims_refresh(&self, user_id: &str) -> Result<(), AuthError>;

    /// Check if user needs to refresh their tokens.
    async fn needs_refresh(&self, user_id: &str) -> Result<bool, AuthError>;

    /// Clear the refresh flag after successful token refresh.
    async fn clear_refresh_flag(&self, user_id: &str) -> Result<(), AuthError>;

    // ========== Layer 3: Permission Cache ==========

    /// Cache user permissions for an organization.
    async fn cache_permissions(
        &self,
        user_id: &str,
        org_id: &str,
        permissions: &UserPermissions,
    ) -> Result<(), AuthError>;

    /// Get cached user permissions for an organization.
    /// Returns None if cache miss (caller should fetch from database).
    async fn get_cached_permissions(
        &self,
        user_id: &str,
        org_id: &str,
    ) -> Result<Option<UserPermissions>, AuthError>;

    /// Invalidate cached permissions for a user.
    /// Call this when permissions change to force re-fetch from database.
    async fn invalidate_permission_cache(&self, user_id: &str) -> Result<(), AuthError>;

    /// Invalidate cached permissions for a specific org.
    async fn invalidate_permission_cache_for_org(
        &self,
        user_id: &str,
        org_id: &str,
    ) -> Result<(), AuthError>;
}

/// Cached user permissions.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UserPermissions {
    /// User's roles in the organization.
    pub roles: Vec<String>,
    /// Organization ID.
    pub org_id: String,
    /// Workspace ID (if applicable).
    pub workspace_id: Option<String>,
    /// Whether user is org owner.
    pub is_owner: bool,
    /// Whether user is org admin.
    pub is_admin: bool,
    /// Timestamp when permissions were cached.
    pub cached_at: i64,
}

impl UserPermissions {
    /// Check if user has a specific role.
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }

    /// Check if user has any of the specified roles.
    pub fn has_any_role(&self, roles: &[&str]) -> bool {
        roles.iter().any(|r| self.has_role(r))
    }

    /// Check if permissions cache has expired.
    pub fn is_expired(&self, ttl_secs: i64) -> bool {
        let now = chrono::Utc::now().timestamp();
        now - self.cached_at > ttl_secs
    }
}

/// Redis key prefixes for claims refresh.
#[cfg(feature = "redis")]
mod keys {
    /// Token version key: `claims:version:{user_id}`
    pub fn token_version(user_id: &str) -> String {
        format!("claims:version:{}", user_id)
    }

    /// Claims refresh flag key: `claims:refresh:{user_id}`
    pub fn refresh_flag(user_id: &str) -> String {
        format!("claims:refresh:{}", user_id)
    }

    /// Permission cache key: `permissions:{user_id}:{org_id}`
    pub fn permission_cache(user_id: &str, org_id: &str) -> String {
        format!("permissions:{}:{}", user_id, org_id)
    }

    /// Permission cache key pattern for a user: `permissions:{user_id}:*`
    pub fn permission_cache_pattern(user_id: &str) -> String {
        format!("permissions:{}:*", user_id)
    }
}

/// Redis-based claims refresh service.
#[cfg(feature = "redis")]
pub struct RedisClaimsRefreshService {
    conn: redis::aio::ConnectionManager,
}

#[cfg(feature = "redis")]
impl RedisClaimsRefreshService {
    /// Create a new Redis claims refresh service.
    pub async fn new(client: &redis::Client) -> Result<Self, AuthError> {
        let conn = client
            .get_connection_manager()
            .await
            .map_err(|e| AuthError::Internal(format!("Redis connection failed: {}", e)))?;

        Ok(Self { conn })
    }

    /// Create from an existing connection manager.
    pub fn from_connection_manager(conn: redis::aio::ConnectionManager) -> Self {
        Self { conn }
    }
}

#[cfg(feature = "redis")]
#[async_trait]
impl ClaimsRefreshService for RedisClaimsRefreshService {
    // ========== Layer 1: Token Version ==========

    async fn get_token_version(&self, user_id: &str) -> Result<i64, AuthError> {
        use redis::AsyncCommands;

        let key = keys::token_version(user_id);
        let mut conn = self.conn.clone();

        let version: Option<i64> = conn
            .get(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis GET failed: {}", e)))?;

        Ok(version.unwrap_or(0))
    }

    async fn increment_token_version(&self, user_id: &str) -> Result<i64, AuthError> {
        use redis::AsyncCommands;

        let key = keys::token_version(user_id);
        let ttl_secs = TOKEN_VERSION_TTL.as_secs() as i64;
        let mut conn = self.conn.clone();

        // INCR atomically increments and returns new value
        let new_version: i64 = conn
            .incr(&key, 1i64)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis INCR failed: {}", e)))?;

        // Set TTL if this is the first increment
        conn.expire::<_, ()>(&key, ttl_secs)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis EXPIRE failed: {}", e)))?;

        info_!(
            user_id = %user_id,
            new_version = new_version,
            "Token version incremented"
        );

        Ok(new_version)
    }

    async fn validate_token_version(
        &self,
        user_id: &str,
        token_version: i64,
    ) -> Result<bool, AuthError> {
        let current_version = self.get_token_version(user_id).await?;

        if token_version < current_version {
            debug_!(
                user_id = %user_id,
                token_version = token_version,
                current_version = current_version,
                "Token version mismatch - token is stale"
            );
            return Ok(false);
        }

        Ok(true)
    }

    // ========== Layer 2: Claims Refresh Flag ==========

    async fn flag_claims_refresh(&self, user_id: &str) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let key = keys::refresh_flag(user_id);
        let ttl_secs = REFRESH_FLAG_TTL.as_secs() as u64;
        let mut conn = self.conn.clone();

        conn.set_ex::<_, _, ()>(&key, "1", ttl_secs)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis SET failed: {}", e)))?;

        debug_!(user_id = %user_id, "Claims refresh flag set");
        Ok(())
    }

    async fn needs_refresh(&self, user_id: &str) -> Result<bool, AuthError> {
        use redis::AsyncCommands;

        let key = keys::refresh_flag(user_id);
        let mut conn = self.conn.clone();

        let exists: bool = conn
            .exists(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis EXISTS failed: {}", e)))?;

        Ok(exists)
    }

    async fn clear_refresh_flag(&self, user_id: &str) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let key = keys::refresh_flag(user_id);
        let mut conn = self.conn.clone();

        conn.del::<_, ()>(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis DEL failed: {}", e)))?;

        debug_!(user_id = %user_id, "Claims refresh flag cleared");
        Ok(())
    }

    // ========== Layer 3: Permission Cache ==========

    async fn cache_permissions(
        &self,
        user_id: &str,
        org_id: &str,
        permissions: &UserPermissions,
    ) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let key = keys::permission_cache(user_id, org_id);
        let ttl_secs = PERMISSION_CACHE_TTL.as_secs() as u64;
        let mut conn = self.conn.clone();

        let value = serde_json::to_string(permissions)
            .map_err(|e| AuthError::Internal(format!("JSON serialize failed: {}", e)))?;

        conn.set_ex::<_, _, ()>(&key, &value, ttl_secs)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis SET failed: {}", e)))?;

        debug_!(
            user_id = %user_id,
            org_id = %org_id,
            "Permissions cached"
        );
        Ok(())
    }

    async fn get_cached_permissions(
        &self,
        user_id: &str,
        org_id: &str,
    ) -> Result<Option<UserPermissions>, AuthError> {
        use redis::AsyncCommands;

        let key = keys::permission_cache(user_id, org_id);
        let mut conn = self.conn.clone();

        let value: Option<String> = conn
            .get(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis GET failed: {}", e)))?;

        match value {
            Some(v) => {
                let permissions: UserPermissions = serde_json::from_str(&v)
                    .map_err(|e| AuthError::Internal(format!("JSON deserialize failed: {}", e)))?;
                Ok(Some(permissions))
            }
            None => Ok(None),
        }
    }

    async fn invalidate_permission_cache(&self, user_id: &str) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let pattern = keys::permission_cache_pattern(user_id);
        let mut conn = self.conn.clone();

        // Use SCAN to find all matching keys
        let keys: Vec<String> = conn
            .keys(&pattern)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis KEYS failed: {}", e)))?;

        if !keys.is_empty() {
            conn.del::<_, ()>(&keys)
                .await
                .map_err(|e| AuthError::Internal(format!("Redis DEL failed: {}", e)))?;

            debug_!(
                user_id = %user_id,
                count = keys.len(),
                "Permission cache invalidated"
            );
        }

        Ok(())
    }

    async fn invalidate_permission_cache_for_org(
        &self,
        user_id: &str,
        org_id: &str,
    ) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let key = keys::permission_cache(user_id, org_id);
        let mut conn = self.conn.clone();

        conn.del::<_, ()>(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis DEL failed: {}", e)))?;

        debug_!(
            user_id = %user_id,
            org_id = %org_id,
            "Permission cache invalidated for org"
        );
        Ok(())
    }
}

/// No-op claims refresh service for when Redis is not available.
///
/// WARNING: This provides NO protection against stale claims.
/// Use only for development/testing.
pub struct NoopClaimsRefreshService;

#[async_trait]
impl ClaimsRefreshService for NoopClaimsRefreshService {
    async fn get_token_version(&self, _user_id: &str) -> Result<i64, AuthError> {
        Ok(0)
    }

    async fn increment_token_version(&self, user_id: &str) -> Result<i64, AuthError> {
        warn_!(user_id = %user_id, "NoopClaimsRefreshService: increment_token_version is no-op");
        Ok(1)
    }

    async fn validate_token_version(
        &self,
        _user_id: &str,
        _token_version: i64,
    ) -> Result<bool, AuthError> {
        // Always valid in noop mode
        Ok(true)
    }

    async fn flag_claims_refresh(&self, user_id: &str) -> Result<(), AuthError> {
        warn_!(user_id = %user_id, "NoopClaimsRefreshService: flag_claims_refresh is no-op");
        Ok(())
    }

    async fn needs_refresh(&self, _user_id: &str) -> Result<bool, AuthError> {
        Ok(false)
    }

    async fn clear_refresh_flag(&self, _user_id: &str) -> Result<(), AuthError> {
        Ok(())
    }

    async fn cache_permissions(
        &self,
        _user_id: &str,
        _org_id: &str,
        _permissions: &UserPermissions,
    ) -> Result<(), AuthError> {
        Ok(())
    }

    async fn get_cached_permissions(
        &self,
        _user_id: &str,
        _org_id: &str,
    ) -> Result<Option<UserPermissions>, AuthError> {
        // Always cache miss
        Ok(None)
    }

    async fn invalidate_permission_cache(&self, _user_id: &str) -> Result<(), AuthError> {
        Ok(())
    }

    async fn invalidate_permission_cache_for_org(
        &self,
        _user_id: &str,
        _org_id: &str,
    ) -> Result<(), AuthError> {
        Ok(())
    }
}

/// Result of validating JWT claims against current state.
#[derive(Debug, Clone)]
pub enum ClaimsValidationResult {
    /// Claims are valid and current.
    Valid,
    /// Token version is stale - token should be rejected.
    VersionStale { current: i64, token: i64 },
    /// Claims need refresh - client should refresh tokens.
    NeedsRefresh,
}

/// Combined claims validator that checks all layers.
pub struct ClaimsValidator<S: ClaimsRefreshService> {
    service: std::sync::Arc<S>,
}

impl<S: ClaimsRefreshService> ClaimsValidator<S> {
    /// Create a new claims validator.
    pub fn new(service: std::sync::Arc<S>) -> Self {
        Self { service }
    }

    /// Validate JWT claims against current state.
    ///
    /// Checks:
    /// 1. Token version (must match or exceed current)
    /// 2. Refresh flag (if set, client should refresh)
    ///
    /// Returns `ClaimsValidationResult` indicating the validation status.
    pub async fn validate(
        &self,
        user_id: &str,
        token_version: i64,
    ) -> Result<ClaimsValidationResult, AuthError> {
        // Layer 1: Check token version
        let current_version = self.service.get_token_version(user_id).await?;
        if token_version < current_version {
            return Ok(ClaimsValidationResult::VersionStale {
                current: current_version,
                token: token_version,
            });
        }

        // Layer 2: Check refresh flag
        if self.service.needs_refresh(user_id).await? {
            return Ok(ClaimsValidationResult::NeedsRefresh);
        }

        Ok(ClaimsValidationResult::Valid)
    }

    /// Get fresh permissions for a user in an organization.
    ///
    /// First checks cache, then falls back to the provided fetch function.
    pub async fn get_permissions<F, Fut>(
        &self,
        user_id: &str,
        org_id: &str,
        fetch_fn: F,
    ) -> Result<UserPermissions, AuthError>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<UserPermissions, AuthError>>,
    {
        // Try cache first
        if let Some(cached) = self.service.get_cached_permissions(user_id, org_id).await? {
            // Check if cache is still valid
            if !cached.is_expired(PERMISSION_CACHE_TTL.as_secs() as i64) {
                return Ok(cached);
            }
        }

        // Cache miss or expired - fetch fresh permissions
        let permissions = fetch_fn().await?;

        // Cache the result
        self.service
            .cache_permissions(user_id, org_id, &permissions)
            .await?;

        Ok(permissions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_noop_service_always_valid() {
        let service = NoopClaimsRefreshService;

        // Version check always succeeds
        assert!(service.validate_token_version("user1", 0).await.unwrap());
        assert!(service.validate_token_version("user1", 100).await.unwrap());

        // Never needs refresh
        assert!(!service.needs_refresh("user1").await.unwrap());

        // Permission cache always misses
        assert!(service
            .get_cached_permissions("user1", "org1")
            .await
            .unwrap()
            .is_none());
    }

    #[test]
    fn test_user_permissions_role_check() {
        let perms = UserPermissions {
            roles: vec!["admin".to_string(), "member".to_string()],
            org_id: "org1".to_string(),
            workspace_id: None,
            is_owner: false,
            is_admin: true,
            cached_at: chrono::Utc::now().timestamp(),
        };

        assert!(perms.has_role("admin"));
        assert!(perms.has_role("member"));
        assert!(!perms.has_role("owner"));
        assert!(perms.has_any_role(&["admin", "owner"]));
        assert!(!perms.has_any_role(&["owner", "super_admin"]));
    }

    #[test]
    fn test_user_permissions_expiry() {
        let old_time = chrono::Utc::now().timestamp() - 120; // 2 minutes ago
        let perms = UserPermissions {
            roles: vec![],
            org_id: "org1".to_string(),
            workspace_id: None,
            is_owner: false,
            is_admin: false,
            cached_at: old_time,
        };

        // 60 second TTL - should be expired
        assert!(perms.is_expired(60));
        // 180 second TTL - should not be expired
        assert!(!perms.is_expired(180));
    }
}
