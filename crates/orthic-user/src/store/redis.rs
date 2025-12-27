//! Redis-backed storage implementations.
//!
//! Provides Redis implementations for stores that need distributed/scalable
//! storage. These are suitable for multi-instance deployments.

use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::{OAuthStateData, OAuthStateStore};
use crate::error::AuthError;
use crate::types::SocialProvider;

// ============================================================
// Redis OAuth State Store
// ============================================================

/// Redis OAuth state data (serializable version).
///
/// We can't directly serialize `Instant`, so we store a timestamp instead.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RedisOAuthStateData {
    /// Provider being used.
    provider: SocialProvider,

    /// Nonce for OIDC (prevents replay attacks).
    nonce: Option<String>,

    /// Original redirect URL after login.
    redirect_url: Option<String>,

    /// Token creation timestamp (Unix seconds).
    created_at_secs: i64,

    /// Token TTL in seconds.
    ttl_secs: u64,
}

impl From<OAuthStateData> for RedisOAuthStateData {
    fn from(data: OAuthStateData) -> Self {
        Self {
            provider: data.provider,
            nonce: data.nonce,
            redirect_url: data.redirect_url,
            created_at_secs: chrono::Utc::now().timestamp(),
            ttl_secs: data.ttl.as_secs(),
        }
    }
}

impl RedisOAuthStateData {
    /// Convert back to OAuthStateData.
    ///
    /// IMPORTANT: The `created_at` Instant is approximated since we can't
    /// restore the exact Instant across process boundaries. This approximation
    /// could be unreliable if system time is adjusted. However, this is safe
    /// because:
    /// 1. Redis TTL is the primary expiration mechanism
    /// 2. We call `is_expired()` before `to_oauth_state_data()` in get_and_remove()
    /// 3. `is_expired()` uses Unix timestamps which are consistent
    ///
    /// Callers should NOT rely on `OAuthStateData::is_expired()` after
    /// deserializing from Redis; use `RedisOAuthStateData::is_expired()` instead.
    fn to_oauth_state_data(&self) -> OAuthStateData {
        let now = chrono::Utc::now().timestamp();
        // Clamp elapsed time to avoid underflow with Instant subtraction
        let elapsed_secs = (now - self.created_at_secs).clamp(0, self.ttl_secs as i64) as u64;

        OAuthStateData {
            provider: self.provider,
            nonce: self.nonce.clone(),
            redirect_url: self.redirect_url.clone(),
            // Approximate the Instant - set it to "elapsed_secs" ago
            // Clamped to ttl_secs to avoid creating an already-expired Instant
            created_at: Instant::now() - Duration::from_secs(elapsed_secs),
            ttl: Duration::from_secs(self.ttl_secs),
        }
    }

    /// Check if expired using Unix timestamps.
    ///
    /// This is more reliable than `OAuthStateData::is_expired()` for Redis
    /// because it uses wall-clock time consistently stored in Redis.
    fn is_expired(&self) -> bool {
        let now = chrono::Utc::now().timestamp();
        let elapsed_secs = (now - self.created_at_secs).max(0) as u64;
        elapsed_secs > self.ttl_secs
    }
}

/// Redis-backed OAuth state store.
///
/// Uses Redis for distributed OAuth state storage.
/// States are automatically expired by Redis TTL.
pub struct RedisOAuthStateStore {
    conn: redis::aio::ConnectionManager,
    key_prefix: String,
}

impl RedisOAuthStateStore {
    /// Create a new Redis OAuth state store from a Redis client.
    pub async fn new(client: &redis::Client) -> Result<Self, AuthError> {
        let conn = client
            .get_connection_manager()
            .await
            .map_err(|e| AuthError::Internal(format!("Redis connection failed: {}", e)))?;

        Ok(Self {
            conn,
            key_prefix: "oauth_state:".to_string(),
        })
    }

    /// Create from an existing connection manager.
    pub fn from_connection_manager(conn: redis::aio::ConnectionManager) -> Self {
        Self {
            conn,
            key_prefix: "oauth_state:".to_string(),
        }
    }

    /// Create with custom key prefix.
    pub fn with_prefix(conn: redis::aio::ConnectionManager, prefix: impl Into<String>) -> Self {
        Self {
            conn,
            key_prefix: prefix.into(),
        }
    }

    fn key(&self, state: &str) -> String {
        format!("{}{}", self.key_prefix, state)
    }
}

#[async_trait]
impl OAuthStateStore for RedisOAuthStateStore {
    async fn store(&self, state: &str, data: OAuthStateData) -> Result<(), AuthError> {
        use redis::AsyncCommands;

        let mut conn = self.conn.clone();

        let redis_data = RedisOAuthStateData::from(data.clone());
        let json = serde_json::to_string(&redis_data)
            .map_err(|e| AuthError::Internal(format!("Serialization failed: {}", e)))?;

        let key = self.key(state);
        let ttl_secs = data.ttl.as_secs() as i64;

        // Set with TTL so Redis auto-expires the key
        conn.set_ex::<_, _, ()>(&key, &json, ttl_secs as u64)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis SET failed: {}", e)))?;

        Ok(())
    }

    async fn get_and_remove(&self, state: &str) -> Result<Option<OAuthStateData>, AuthError> {
        use redis::AsyncCommands;

        let mut conn = self.conn.clone();
        let key = self.key(state);

        // Get and delete atomically using GETDEL
        let json: Option<String> = conn
            .get_del(&key)
            .await
            .map_err(|e| AuthError::Internal(format!("Redis GETDEL failed: {}", e)))?;

        match json {
            Some(data) => {
                let redis_data: RedisOAuthStateData = serde_json::from_str(&data)
                    .map_err(|e| AuthError::Internal(format!("Deserialization failed: {}", e)))?;

                // Check if expired (Redis TTL should handle this, but double-check)
                if redis_data.is_expired() {
                    return Ok(None);
                }

                Ok(Some(redis_data.to_oauth_state_data()))
            }
            None => Ok(None),
        }
    }

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        // Redis handles expiration automatically via TTL.
        // This method is a no-op for Redis implementation.
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redis_oauth_state_data_serialization() {
        let data = OAuthStateData {
            provider: SocialProvider::Google,
            nonce: Some("test_nonce".to_string()),
            redirect_url: Some("/dashboard".to_string()),
            created_at: Instant::now(),
            ttl: Duration::from_secs(600),
        };

        let redis_data = RedisOAuthStateData::from(data);
        let json = serde_json::to_string(&redis_data).unwrap();

        let deserialized: RedisOAuthStateData = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.provider, SocialProvider::Google);
        assert_eq!(deserialized.nonce, Some("test_nonce".to_string()));
        assert_eq!(deserialized.ttl_secs, 600);
    }

    #[test]
    fn test_redis_oauth_state_data_expiration() {
        let data = RedisOAuthStateData {
            provider: SocialProvider::Google,
            nonce: None,
            redirect_url: None,
            created_at_secs: chrono::Utc::now().timestamp() - 700, // 700 seconds ago
            ttl_secs: 600,                                         // 600 second TTL
        };

        // Should be expired
        assert!(data.is_expired());
    }

    #[test]
    fn test_redis_oauth_state_data_not_expired() {
        let data = RedisOAuthStateData {
            provider: SocialProvider::Google,
            nonce: None,
            redirect_url: None,
            created_at_secs: chrono::Utc::now().timestamp() - 100, // 100 seconds ago
            ttl_secs: 600,                                         // 600 second TTL
        };

        // Should not be expired
        assert!(!data.is_expired());
    }

    #[test]
    fn test_to_oauth_state_data_preserves_fields() {
        let now = chrono::Utc::now().timestamp();
        let redis_data = RedisOAuthStateData {
            provider: SocialProvider::GitHub,
            nonce: Some("nonce123".to_string()),
            redirect_url: Some("/callback".to_string()),
            created_at_secs: now - 50, // 50 seconds ago
            ttl_secs: 600,
        };

        let oauth_data = redis_data.to_oauth_state_data();
        assert_eq!(oauth_data.provider, SocialProvider::GitHub);
        assert_eq!(oauth_data.nonce, Some("nonce123".to_string()));
        assert_eq!(oauth_data.redirect_url, Some("/callback".to_string()));
        assert_eq!(oauth_data.ttl, Duration::from_secs(600));
        // The created_at approximation should make is_expired() work
        assert!(!oauth_data.is_expired());
    }
}
