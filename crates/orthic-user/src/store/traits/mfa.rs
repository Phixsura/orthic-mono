//! MFA token storage trait.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

use async_trait::async_trait;

use crate::error::AuthError;

/// Temporary MFA token data.
#[derive(Debug, Clone)]
pub struct MfaTokenData {
    /// User ID associated with the token.
    pub user_id: String,

    /// User email for session creation.
    pub email: String,

    /// Available MFA methods.
    pub methods: Vec<String>,

    /// Token creation time.
    pub created_at: Instant,

    /// Token TTL.
    pub ttl: Duration,
}

impl MfaTokenData {
    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

/// Trait for temporary MFA token storage.
///
/// MFA tokens are short-lived (typically 5 minutes) and are used
/// to track the MFA verification state between the initial login
/// and the MFA code submission.
#[async_trait]
pub trait MfaTokenStore: Send + Sync {
    /// Store an MFA token.
    async fn store(&self, token: &str, data: MfaTokenData) -> Result<(), AuthError>;

    /// Get MFA token data.
    async fn get(&self, token: &str) -> Result<Option<MfaTokenData>, AuthError>;

    /// Remove an MFA token (after successful verification or expiration).
    async fn remove(&self, token: &str) -> Result<(), AuthError>;

    /// Cleanup expired tokens.
    async fn cleanup_expired(&self) -> Result<i64, AuthError>;
}

/// In-memory MFA token store.
///
/// Suitable for single-instance deployments. For distributed systems,
/// use a Redis-backed implementation instead.
#[derive(Clone)]
pub struct InMemoryMfaTokenStore {
    tokens: Arc<RwLock<HashMap<String, MfaTokenData>>>,
}

impl Default for InMemoryMfaTokenStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryMfaTokenStore {
    /// Create a new in-memory MFA token store.
    pub fn new() -> Self {
        Self {
            tokens: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl MfaTokenStore for InMemoryMfaTokenStore {
    async fn store(&self, token: &str, data: MfaTokenData) -> Result<(), AuthError> {
        let mut tokens = self.tokens.write().await;
        tokens.insert(token.to_string(), data);
        Ok(())
    }

    async fn get(&self, token: &str) -> Result<Option<MfaTokenData>, AuthError> {
        let tokens = self.tokens.read().await;
        match tokens.get(token) {
            Some(data) if !data.is_expired() => Ok(Some(data.clone())),
            _ => Ok(None),
        }
    }

    async fn remove(&self, token: &str) -> Result<(), AuthError> {
        let mut tokens = self.tokens.write().await;
        tokens.remove(token);
        Ok(())
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let mut tokens = self.tokens.write().await;
        let before = tokens.len();
        tokens.retain(|_, data| !data.is_expired());
        Ok((before - tokens.len()) as i64)
    }
}
