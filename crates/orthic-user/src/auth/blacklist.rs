//! Token blacklist for JWT revocation.
//!
//! Uses Redis to store revoked token JTIs (JWT IDs) with automatic expiration.
//! This provides immediate token revocation for security-critical scenarios
//! like forced logout or compromised tokens.
//!
//! # Design
//!
//! - Access tokens are short-lived (15 min), so we only blacklist for their remaining TTL
//! - Refresh tokens are handled via `user_sessions.revoked_at` in PostgreSQL
//! - JTIs are stored as Redis keys with TTL matching token expiration
//!
//! # Usage
//!
//! ```ignore
//! let blacklist = RedisTokenBlacklist::new(redis_client).await?;
//!
//! // Revoke a token
//! blacklist.revoke("jti_abc123", Duration::from_secs(900)).await?;
//!
//! // Check if revoked
//! if blacklist.is_revoked("jti_abc123").await? {
//!     return Err(AuthError::TokenRevoked);
//! }
//! ```

use async_trait::async_trait;
#[cfg(feature = "redis")]
use orthic_telemetry::{debug_, info_};
use orthic_telemetry::warn_;
use std::sync::Arc;
use std::time::Duration;

use crate::error::AuthError;

/// Token blacklist trait for JWT revocation.
#[async_trait]
pub trait TokenBlacklist: Send + Sync {
    /// Add a token JTI to the blacklist.
    ///
    /// # Arguments
    /// * `jti` - The JWT ID to revoke
    /// * `ttl` - How long to keep in blacklist (should match token's remaining TTL)
    async fn revoke(&self, jti: &str, ttl: Duration) -> Result<(), AuthError>;

    /// Check if a token JTI is blacklisted.
    async fn is_revoked(&self, jti: &str) -> Result<bool, AuthError>;

    /// Revoke all tokens for a user by storing a "revoke before" timestamp.
    ///
    /// Any token issued before this timestamp should be considered revoked.
    async fn revoke_all_for_user(&self, user_id: &str, ttl: Duration) -> Result<(), AuthError>;

    /// Check if tokens for a user issued before a certain time are revoked.
    ///
    /// Returns the timestamp before which all tokens are revoked, if any.
    async fn get_user_revoke_before(&self, user_id: &str) -> Result<Option<i64>, AuthError>;
}

/// Redis key prefixes for token blacklist.
#[cfg(feature = "redis")]
mod keys {
    /// Prefix for individual revoked JTIs: `token:revoked:{jti}`
    pub fn revoked_jti(jti: &str) -> String {
        format!("token:revoked:{}", jti)
    }

    /// Prefix for user-wide revocation: `token:user_revoke:{user_id}`
    pub fn user_revoke_before(user_id: &str) -> String {
        format!("token:user_revoke:{}", user_id)
    }
}

/// Redis-based token blacklist implementation.
#[cfg(feature = "redis")]
pub struct RedisTokenBlacklist {
    conn: redis::aio::ConnectionManager,
}

#[cfg(feature = "redis")]
impl RedisTokenBlacklist {
    /// Create a new Redis token blacklist.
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
impl TokenBlacklist for RedisTokenBlacklist {
    async fn revoke(&self, jti: &str, ttl: Duration) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let key = keys::revoked_jti(jti);
        let ttl_secs = ttl.as_secs().max(1) as i64;

        let mut conn = self.conn.clone();
        conn.set_ex::<_, _, ()>(&key, "1", ttl_secs as u64)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis SET failed: {}", e)))?;

        debug_!(jti = %jti, ttl_secs = %ttl_secs, "Token added to blacklist");
        Ok(())
    }

    async fn is_revoked(&self, jti: &str) -> Result<bool, AuthError> {
        use redis::AsyncCommands;

        let key = keys::revoked_jti(jti);
        let mut conn = self.conn.clone();

        let exists: bool = conn
            .exists(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis EXISTS failed: {}", e)))?;

        Ok(exists)
    }

    async fn revoke_all_for_user(&self, user_id: &str, ttl: Duration) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let key = keys::user_revoke_before(user_id);
        let now = chrono::Utc::now().timestamp();
        let ttl_secs = ttl.as_secs().max(1);

        let mut conn = self.conn.clone();
        conn.set_ex::<_, _, ()>(&key, now, ttl_secs)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis SET failed: {}", e)))?;

        info_!(user_id = %user_id, revoke_before = %now, "All tokens revoked for user");
        Ok(())
    }

    async fn get_user_revoke_before(&self, user_id: &str) -> Result<Option<i64>, AuthError> {
        use redis::AsyncCommands;

        let key = keys::user_revoke_before(user_id);
        let mut conn = self.conn.clone();

        let timestamp: Option<i64> = conn
            .get(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis GET failed: {}", e)))?;

        Ok(timestamp)
    }
}

/// No-op blacklist for when Redis is not available.
///
/// Always returns "not revoked" - use only for development/testing.
pub struct NoopTokenBlacklist;

#[async_trait]
impl TokenBlacklist for NoopTokenBlacklist {
    async fn revoke(&self, jti: &str, _ttl: Duration) -> Result<(), AuthError> {
        warn_!(jti = %jti, "NoopTokenBlacklist: revoke called but no-op");
        Ok(())
    }

    async fn is_revoked(&self, _jti: &str) -> Result<bool, AuthError> {
        Ok(false)
    }

    async fn revoke_all_for_user(&self, user_id: &str, _ttl: Duration) -> Result<(), AuthError> {
        warn_!(user_id = %user_id, "NoopTokenBlacklist: revoke_all_for_user called but no-op");
        Ok(())
    }

    async fn get_user_revoke_before(&self, _user_id: &str) -> Result<Option<i64>, AuthError> {
        Ok(None)
    }
}

/// Combined blacklist checker that checks both individual JTI and user-wide revocation.
pub struct BlacklistChecker<B: TokenBlacklist> {
    blacklist: Arc<B>,
}

impl<B: TokenBlacklist> BlacklistChecker<B> {
    pub fn new(blacklist: Arc<B>) -> Self {
        Self { blacklist }
    }

    /// Check if a token should be considered revoked.
    ///
    /// Checks both:
    /// 1. Individual JTI blacklist
    /// 2. User-wide revocation (tokens issued before revoke timestamp)
    pub async fn is_token_revoked(
        &self,
        jti: &str,
        user_id: &str,
        issued_at: i64,
    ) -> Result<bool, AuthError> {
        // Check individual JTI first (faster)
        if self.blacklist.is_revoked(jti).await? {
            return Ok(true);
        }

        // Check user-wide revocation
        if let Some(revoke_before) = self.blacklist.get_user_revoke_before(user_id).await? {
            if issued_at < revoke_before {
                return Ok(true);
            }
        }

        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_noop_blacklist() {
        let blacklist = NoopTokenBlacklist;

        // Revoke should succeed (no-op)
        blacklist
            .revoke("jti_123", Duration::from_secs(60))
            .await
            .unwrap();

        // Should never be revoked
        assert!(!blacklist.is_revoked("jti_123").await.unwrap());

        // User revoke should succeed (no-op)
        blacklist
            .revoke_all_for_user("usr_123", Duration::from_secs(3600))
            .await
            .unwrap();

        // Should return None
        assert!(blacklist
            .get_user_revoke_before("usr_123")
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn test_blacklist_checker_with_noop() {
        let blacklist = Arc::new(NoopTokenBlacklist);
        let checker = BlacklistChecker::new(blacklist);

        let now = chrono::Utc::now().timestamp();

        // Should never be revoked with noop
        assert!(!checker
            .is_token_revoked("jti_123", "usr_456", now)
            .await
            .unwrap());
    }

    #[tokio::test]
    async fn test_blacklist_checker_jti_revoked() {
        use std::collections::HashMap;
        use std::sync::Mutex;

        // Mock blacklist that tracks revoked JTIs
        struct MockBlacklist {
            revoked_jtis: Arc<Mutex<HashMap<String, bool>>>,
            user_revoke_timestamps: Arc<Mutex<HashMap<String, i64>>>,
        }

        #[async_trait::async_trait]
        impl TokenBlacklist for MockBlacklist {
            async fn revoke(&self, jti: &str, _ttl: Duration) -> Result<(), AuthError> {
                self.revoked_jtis
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(jti.to_string(), true);
                Ok(())
            }

            async fn is_revoked(&self, jti: &str) -> Result<bool, AuthError> {
                Ok(self
                    .revoked_jtis
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains_key(jti))
            }

            async fn revoke_all_for_user(
                &self,
                user_id: &str,
                _ttl: Duration,
            ) -> Result<(), AuthError> {
                let now = chrono::Utc::now().timestamp();
                self.user_revoke_timestamps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(user_id.to_string(), now);
                Ok(())
            }

            async fn get_user_revoke_before(
                &self,
                user_id: &str,
            ) -> Result<Option<i64>, AuthError> {
                Ok(self
                    .user_revoke_timestamps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(user_id)
                    .copied())
            }
        }

        let mock = Arc::new(MockBlacklist {
            revoked_jtis: Arc::new(Mutex::new(HashMap::new())),
            user_revoke_timestamps: Arc::new(Mutex::new(HashMap::new())),
        });

        let checker = BlacklistChecker::new(mock.clone());

        // Token should not be revoked initially
        assert!(!checker
            .is_token_revoked("jti_123", "usr_456", 1000)
            .await
            .unwrap());

        // Revoke the JTI
        mock.revoke("jti_123", Duration::from_secs(60))
            .await
            .unwrap();

        // Token should now be revoked
        assert!(checker
            .is_token_revoked("jti_123", "usr_456", 1000)
            .await
            .unwrap());
    }

    #[tokio::test]
    async fn test_blacklist_checker_user_revoked() {
        use std::collections::HashMap;
        use std::sync::Mutex;

        struct MockBlacklist {
            revoked_jtis: Arc<Mutex<HashMap<String, bool>>>,
            user_revoke_timestamps: Arc<Mutex<HashMap<String, i64>>>,
        }

        #[async_trait::async_trait]
        impl TokenBlacklist for MockBlacklist {
            async fn revoke(&self, jti: &str, _ttl: Duration) -> Result<(), AuthError> {
                self.revoked_jtis
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(jti.to_string(), true);
                Ok(())
            }

            async fn is_revoked(&self, jti: &str) -> Result<bool, AuthError> {
                Ok(self
                    .revoked_jtis
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains_key(jti))
            }

            async fn revoke_all_for_user(
                &self,
                user_id: &str,
                _ttl: Duration,
            ) -> Result<(), AuthError> {
                let now = chrono::Utc::now().timestamp();
                self.user_revoke_timestamps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(user_id.to_string(), now);
                Ok(())
            }

            async fn get_user_revoke_before(
                &self,
                user_id: &str,
            ) -> Result<Option<i64>, AuthError> {
                Ok(self
                    .user_revoke_timestamps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(user_id)
                    .copied())
            }
        }

        let mock = Arc::new(MockBlacklist {
            revoked_jtis: Arc::new(Mutex::new(HashMap::new())),
            user_revoke_timestamps: Arc::new(Mutex::new(HashMap::new())),
        });

        let checker = BlacklistChecker::new(mock.clone());

        let old_timestamp = chrono::Utc::now().timestamp() - 3600; // 1 hour ago
        let new_timestamp = chrono::Utc::now().timestamp();

        // Old token should not be revoked initially
        assert!(!checker
            .is_token_revoked("jti_123", "usr_456", old_timestamp)
            .await
            .unwrap());

        // Revoke all tokens for user
        mock.revoke_all_for_user("usr_456", Duration::from_secs(3600))
            .await
            .unwrap();

        // Old token should be revoked (issued before revoke timestamp)
        assert!(checker
            .is_token_revoked("jti_123", "usr_456", old_timestamp)
            .await
            .unwrap());

        // New token should NOT be revoked (issued after revoke timestamp)
        assert!(!checker
            .is_token_revoked("jti_789", "usr_456", new_timestamp)
            .await
            .unwrap());
    }

    #[tokio::test]
    async fn test_noop_blacklist_always_returns_not_revoked() {
        let blacklist = NoopTokenBlacklist;

        // Multiple revoke calls should succeed but do nothing
        for i in 0..10 {
            blacklist
                .revoke(&format!("jti_{}", i), Duration::from_secs(60))
                .await
                .unwrap();
        }

        // All should still be "not revoked"
        for i in 0..10 {
            assert!(!blacklist.is_revoked(&format!("jti_{}", i)).await.unwrap());
        }

        // User revoke should also do nothing
        blacklist
            .revoke_all_for_user("usr_123", Duration::from_secs(3600))
            .await
            .unwrap();
        assert!(blacklist
            .get_user_revoke_before("usr_123")
            .await
            .unwrap()
            .is_none());
    }
}
