//! Session storage trait.

use async_trait::async_trait;

use crate::error::AuthError;
use crate::types::Session;

/// Options for listing sessions.
#[derive(Debug, Clone, Default)]
pub struct ListSessionsOptions {
    /// Filter by user ID.
    pub user_id: Option<String>,

    /// Include revoked sessions.
    pub include_revoked: bool,

    /// Include expired sessions.
    pub include_expired: bool,
}

/// Data for creating a session.
#[derive(Debug, Clone)]
pub struct CreateSession {
    pub id: String,
    pub user_id: String,
    pub token_hash: String,
    pub token_family: String,
    pub auth_method: crate::types::AuthMethod,
    pub organization_id: Option<String>,
    pub ip_address: Option<std::net::IpAddr>,
    pub user_agent: Option<String>,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Session storage trait.
#[async_trait]
pub trait SessionStore: Send + Sync {
    /// Get a session by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<Session>, AuthError>;

    /// Get a session by token hash.
    async fn get_by_token_hash(&self, hash: &str) -> Result<Option<Session>, AuthError>;

    /// Create a new session.
    async fn create(&self, session: CreateSession) -> Result<Session, AuthError>;

    /// Update session's last active time.
    async fn touch(&self, id: &str) -> Result<(), AuthError>;

    /// Update session's token (for rotation).
    async fn update_token(
        &self,
        id: &str,
        new_hash: &str,
        new_family: &str,
        new_expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), AuthError>;

    /// Revoke a session.
    async fn revoke(&self, id: &str) -> Result<(), AuthError>;

    /// Revoke all sessions for a user.
    async fn revoke_all_for_user(&self, user_id: &str) -> Result<u64, AuthError>;

    /// Revoke all sessions for a user except one.
    async fn revoke_all_except(
        &self,
        user_id: &str,
        keep_session_id: &str,
    ) -> Result<u64, AuthError>;

    /// List sessions.
    async fn list(&self, options: ListSessionsOptions) -> Result<Vec<Session>, AuthError>;

    /// Count active sessions for a user.
    async fn count_active_for_user(&self, user_id: &str) -> Result<u64, AuthError>;

    /// Clean up expired sessions.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;

    /// Check for token family reuse (security: detect token theft).
    async fn check_family_reuse(
        &self,
        family: &str,
        current_session_id: &str,
    ) -> Result<bool, AuthError>;
}
