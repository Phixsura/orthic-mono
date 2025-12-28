//! Password reset token storage trait.

use async_trait::async_trait;

use crate::error::AuthError;

/// Data for creating a reset token.
#[derive(Debug, Clone)]
pub struct CreateResetToken {
    pub user_id: String,
    pub token_hash: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Password reset token storage trait.
#[async_trait]
pub trait ResetTokenStore: Send + Sync {
    /// Create a new reset token.
    async fn create(&self, token: CreateResetToken) -> Result<String, AuthError>;

    /// Find a reset token by hash.
    async fn find_by_hash(&self, hash: &str) -> Result<Option<crate::auth::ResetToken>, AuthError>;

    /// Mark token as used.
    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError>;

    /// Clean up expired tokens.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}
