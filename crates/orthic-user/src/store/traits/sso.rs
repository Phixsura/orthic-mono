//! SSO state storage trait.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

use async_trait::async_trait;

use crate::error::AuthError;

/// SSO state data for CSRF and PKCE protection.
#[derive(Debug, Clone)]
pub struct SsoStateData {
    /// Identity provider ID.
    pub idp_id: String,

    /// Organization ID.
    pub organization_id: String,

    /// PKCE code verifier.
    pub pkce_verifier: Option<String>,

    /// Nonce for ID token validation.
    pub nonce: Option<String>,

    /// Original redirect URL after login.
    pub redirect_url: Option<String>,

    /// Created timestamp.
    pub created_at: Instant,

    /// Time-to-live.
    pub ttl: Duration,
}

impl SsoStateData {
    /// Check if the state has expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

/// SSO state storage trait.
#[async_trait]
pub trait SsoStateStore: Send + Sync {
    /// Store SSO state.
    async fn store(&self, state: &str, data: SsoStateData) -> Result<(), AuthError>;

    /// Get and remove SSO state (single use).
    async fn get_and_remove(&self, state: &str) -> Result<Option<SsoStateData>, AuthError>;

    /// Clean up expired states.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

/// In-memory SSO state store.
pub struct InMemorySsoStateStore {
    states: Arc<RwLock<HashMap<String, SsoStateData>>>,
}

impl Default for InMemorySsoStateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemorySsoStateStore {
    /// Create a new in-memory SSO state store.
    pub fn new() -> Self {
        Self {
            states: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl SsoStateStore for InMemorySsoStateStore {
    async fn store(&self, state: &str, data: SsoStateData) -> Result<(), AuthError> {
        let mut states = self.states.write().await;
        states.insert(state.to_string(), data);
        Ok(())
    }

    async fn get_and_remove(&self, state: &str) -> Result<Option<SsoStateData>, AuthError> {
        let mut states = self.states.write().await;
        match states.remove(state) {
            Some(data) if !data.is_expired() => Ok(Some(data)),
            _ => Ok(None),
        }
    }

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let mut states = self.states.write().await;
        let before = states.len();
        states.retain(|_, data| !data.is_expired());
        Ok((before - states.len()) as u64)
    }
}
