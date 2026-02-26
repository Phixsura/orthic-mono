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
    async fn revoke_all_for_user(&self, user_id: &str) -> Result<i64, AuthError>;

    /// Revoke all sessions for a user except one.
    async fn revoke_all_except(
        &self,
        user_id: &str,
        keep_session_id: &str,
    ) -> Result<i64, AuthError>;

    /// List sessions.
    async fn list(&self, options: ListSessionsOptions) -> Result<Vec<Session>, AuthError>;

    /// Count active sessions for a user.
    async fn count_active_for_user(&self, user_id: &str) -> Result<i64, AuthError>;

    /// Atomically create a session if under the limit (MED-005 fix).
    ///
    /// This method uses a database transaction with row locking to:
    /// 1. Lock user's sessions (preventing concurrent creates)
    /// 2. Count current active sessions
    /// 3. Create session only if under limit
    ///
    /// This prevents the race condition where multiple concurrent requests
    /// all pass the session limit check and create sessions.
    ///
    /// Returns:
    /// - `Ok(AtomicCreateResult::Success(session))` - Session created successfully
    /// - `Ok(AtomicCreateResult::LimitExceeded { active_count, limit })` - Limit reached
    async fn atomic_create_if_under_limit(
        &self,
        session: CreateSession,
        max_sessions: i64,
    ) -> Result<AtomicCreateResult, AuthError>;

    /// Clean up expired sessions.
    async fn cleanup_expired(&self) -> Result<i64, AuthError>;

    /// Check for token family reuse (security: detect token theft).
    async fn check_family_reuse(
        &self,
        family: &str,
        current_session_id: &str,
    ) -> Result<bool, AuthError>;

    /// Atomically refresh a session with row locking (CRIT-004 fix).
    ///
    /// This method uses `SELECT ... FOR UPDATE` to prevent race conditions
    /// between checking family reuse and updating the token.
    ///
    /// Returns:
    /// - `Ok(AtomicRefreshResult::Success(session))` - Token refreshed successfully
    /// - `Ok(AtomicRefreshResult::TokenReused(user_id))` - Family reuse detected, caller should revoke all
    /// - `Ok(AtomicRefreshResult::NotFound)` - Session not found
    /// - `Ok(AtomicRefreshResult::Expired)` - Session is expired or revoked
    async fn atomic_refresh(
        &self,
        token_hash: &str,
        expected_family: &str,
        new_hash: &str,
        new_family: &str,
        new_expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<AtomicRefreshResult, AuthError>;
}

/// Result of an atomic refresh operation.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum AtomicRefreshResult {
    /// Refresh succeeded, contains the updated session.
    Success(Session),
    /// Token family reuse detected (stolen token), contains user_id for revocation.
    TokenReused(String),
    /// Session not found by token hash.
    NotFound,
    /// Session is expired or revoked.
    Expired,
}

/// Result of an atomic session create operation (MED-005 fix).
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum AtomicCreateResult {
    /// Session created successfully.
    Success(Session),
    /// Session limit exceeded.
    LimitExceeded {
        /// Current active session count.
        active_count: i64,
        /// Configured limit.
        limit: i64,
    },
}
