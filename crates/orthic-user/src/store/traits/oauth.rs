//! OAuth state storage trait.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

use async_trait::async_trait;

use crate::error::AuthError;
use crate::types::SocialProvider;

/// OAuth state data for CSRF protection.
#[derive(Debug, Clone)]
pub struct OAuthStateData {
    /// Provider being used.
    pub provider: SocialProvider,

    /// Nonce for OIDC (prevents replay attacks).
    pub nonce: Option<String>,

    /// Original redirect URL after login.
    pub redirect_url: Option<String>,

    /// Token creation time.
    pub created_at: Instant,

    /// Token TTL (typically 10 minutes).
    pub ttl: Duration,
}

impl OAuthStateData {
    /// Check if the state is expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

/// Trait for OAuth state token storage.
///
/// OAuth state tokens are used for CSRF protection during the OAuth flow.
/// They should be short-lived (typically 10 minutes).
#[async_trait]
pub trait OAuthStateStore: Send + Sync {
    /// Store an OAuth state.
    async fn store(&self, state: &str, data: OAuthStateData) -> Result<(), AuthError>;

    /// Get OAuth state data and remove it (single use).
    async fn get_and_remove(&self, state: &str) -> Result<Option<OAuthStateData>, AuthError>;

    /// Cleanup expired states.
    async fn cleanup_expired(&self) -> Result<i64, AuthError>;
}

/// In-memory OAuth state store.
///
/// Suitable for single-instance deployments. For distributed systems,
/// use a Redis-backed implementation instead.
#[derive(Clone)]
pub struct InMemoryOAuthStateStore {
    states: Arc<RwLock<HashMap<String, OAuthStateData>>>,
}

impl Default for InMemoryOAuthStateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryOAuthStateStore {
    /// Create a new in-memory OAuth state store.
    pub fn new() -> Self {
        Self {
            states: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl OAuthStateStore for InMemoryOAuthStateStore {
    async fn store(&self, state: &str, data: OAuthStateData) -> Result<(), AuthError> {
        let mut states = self.states.write().await;
        states.insert(state.to_string(), data);
        Ok(())
    }

    async fn get_and_remove(&self, state: &str) -> Result<Option<OAuthStateData>, AuthError> {
        let mut states = self.states.write().await;
        match states.remove(state) {
            Some(data) if !data.is_expired() => Ok(Some(data)),
            _ => Ok(None),
        }
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let mut states = self.states.write().await;
        let before = states.len();
        states.retain(|_, data| !data.is_expired());
        Ok((before - states.len()) as i64)
    }
}
