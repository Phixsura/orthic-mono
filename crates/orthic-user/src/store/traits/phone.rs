//! Phone verification code storage trait.

use async_trait::async_trait;

use crate::error::AuthError;

/// Data for creating a phone verification code.
#[derive(Debug, Clone)]
pub struct CreatePhoneCode {
    pub phone: String,
    pub code_hash: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Phone verification code storage trait.
#[async_trait]
pub trait PhoneCodeStore: Send + Sync {
    /// Create a new verification code.
    async fn create(&self, code: CreatePhoneCode) -> Result<String, AuthError>;

    /// Find most recent code for a phone number.
    async fn find_recent(
        &self,
        phone: &str,
    ) -> Result<Option<crate::auth::phone::PhoneCode>, AuthError>;

    /// Increment failed verification attempts.
    async fn increment_attempts(&self, id: &str) -> Result<(), AuthError>;

    /// Mark code as verified.
    async fn mark_as_verified(&self, id: &str) -> Result<(), AuthError>;

    /// Clean up expired/verified codes.
    async fn cleanup_expired(&self) -> Result<i64, AuthError>;
}
