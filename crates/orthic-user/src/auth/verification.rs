//! Email verification service.
//!
//! Provides email verification functionality:
//! - Generate verification tokens with expiration
//! - Send verification emails (integration point for email service)
//! - Verify tokens and activate accounts
//! - Resend verification emails

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::AuthError;
use crate::store::{CreateResetToken, ResetTokenStore, UserStore};

/// Email verification request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailVerificationRequest {
    /// User email address.
    pub email: String,
}

/// Email verification confirm request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailVerificationConfirmRequest {
    /// Verification token (from email link).
    pub token: String,
}

/// Email verification service configuration.
#[derive(Debug, Clone)]
pub struct EmailVerificationConfig {
    /// Token expiration duration (default: 24 hours).
    pub token_ttl: Duration,
}

impl Default for EmailVerificationConfig {
    fn default() -> Self {
        Self {
            token_ttl: Duration::hours(24),
        }
    }
}

/// Email verification service.
///
/// Handles email verification flow:
/// 1. User registers → verification email sent with token
/// 2. User clicks link → token verified
/// 3. Account activated (email_verified = true)
pub struct EmailVerificationService<U: UserStore, R: ResetTokenStore> {
    user_store: Arc<U>,
    token_store: Arc<R>,
    config: EmailVerificationConfig,
}

impl<U: UserStore, R: ResetTokenStore> EmailVerificationService<U, R> {
    /// Create a new email verification service.
    pub fn new(
        user_store: Arc<U>,
        token_store: Arc<R>,
        config: EmailVerificationConfig,
    ) -> Self {
        Self {
            user_store,
            token_store,
            config,
        }
    }

    /// Request email verification for a user.
    ///
    /// This method:
    /// 1. Finds user by email
    /// 2. Generates a secure verification token
    /// 3. Stores token hash in database
    /// 4. Returns token for email sending
    ///
    /// **Note**: Returns error if user not found or already verified.
    pub async fn request_verification(
        &self,
        request: EmailVerificationRequest,
    ) -> Result<String, AuthError> {
        // Find user by email
        let user = self
            .user_store
            .get_by_email(&request.email)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(request.email.clone()))?;

        // Check if already verified
        if user.email_verified {
            return Err(AuthError::EmailAlreadyVerified);
        }

        // Check if deleted
        if user.deleted_at.is_some() {
            return Err(AuthError::UserNotFound(user.id.clone()));
        }

        // Generate verification token
        let token = Self::generate_token();
        let token_hash = Self::hash_token(&token);
        let expires_at = Utc::now() + self.config.token_ttl;

        // Store token in database (reuse password_reset_tokens table)
        self.token_store
            .create(CreateResetToken {
                user_id: user.id.clone(),
                token_hash,
                expires_at,
            })
            .await?;

        // Return the actual token (not the hash) for email sending
        Ok(token)
    }

    /// Verify email with token.
    ///
    /// This method:
    /// 1. Verifies token (not expired, not used)
    /// 2. Marks user email as verified
    /// 3. Marks token as used
    pub async fn confirm_verification(
        &self,
        request: EmailVerificationConfirmRequest,
    ) -> Result<(), AuthError> {
        // Hash token for lookup
        let token_hash = Self::hash_token(&request.token);

        // Find verification token by hash
        let reset_token = self
            .token_store
            .find_by_hash(&token_hash)
            .await?
            .ok_or(AuthError::InvalidVerificationToken)?;

        // Verify token not expired
        if Utc::now() > reset_token.expires_at {
            return Err(AuthError::VerificationTokenExpired);
        }

        // Verify token not already used
        if reset_token.used_at.is_some() {
            return Err(AuthError::VerificationTokenUsed);
        }

        // Mark user email as verified
        self.user_store
            .verify_email(&reset_token.user_id)
            .await
            .map_err(|_| AuthError::Internal("Failed to verify email".into()))?;

        // Mark token as used
        self.token_store
            .mark_as_used(&reset_token.id)
            .await?;

        Ok(())
    }

    /// Resend verification email.
    ///
    /// Identical to request_verification but more explicit naming.
    pub async fn resend_verification(
        &self,
        request: EmailVerificationRequest,
    ) -> Result<String, AuthError> {
        self.request_verification(request).await
    }

    // Helper methods

    /// Generate a cryptographically secure verification token.
    pub fn generate_token() -> String {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let bytes: Vec<u8> = (0..32).map(|_| rng.gen()).collect();
        base64_url_encode(&bytes)
    }

    /// Hash token for secure storage (SHA256).
    pub fn hash_token(token: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

/// Base64 URL-safe encoding.
fn base64_url_encode(data: &[u8]) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    URL_SAFE_NO_PAD.encode(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_email_verification_config_default() {
        let config = EmailVerificationConfig::default();
        assert_eq!(config.token_ttl.num_hours(), 24);
    }

    #[test]
    fn test_generate_token() {
        let token1 = EmailVerificationService::<
            crate::store::PgUserStore,
            crate::store::PgResetTokenStore,
        >::generate_token();
        let token2 = EmailVerificationService::<
            crate::store::PgUserStore,
            crate::store::PgResetTokenStore,
        >::generate_token();

        // Tokens should be unique
        assert_ne!(token1, token2);

        // Tokens should be base64 URL-safe
        assert!(token1.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn test_hash_token() {
        type TestService =
            EmailVerificationService<crate::store::PgUserStore, crate::store::PgResetTokenStore>;
        let token = "test_token_123";
        let hash1 = TestService::hash_token(token);
        let hash2 = TestService::hash_token(token);

        // Same token should produce same hash
        assert_eq!(hash1, hash2);

        // Different token should produce different hash
        let hash3 = TestService::hash_token("different_token");
        assert_ne!(hash1, hash3);

        // Hash should be hex string
        assert!(hash1.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_email_verification_request_serialization() {
        let request = EmailVerificationRequest {
            email: "user@example.com".to_string(),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("user@example.com"));

        let deserialized: EmailVerificationRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.email, "user@example.com");
    }

    #[test]
    fn test_email_verification_confirm_request_serialization() {
        let request = EmailVerificationConfirmRequest {
            token: "test_token".to_string(),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("test_token"));
    }
}
