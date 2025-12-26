//! Email verification service.
//!
//! Provides email verification functionality:
//! - Generate verification tokens with expiration
//! - Send verification emails via configured EmailSender
//! - Verify tokens and activate accounts
//! - Resend verification emails

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::AuthError;
use crate::notify::{EmailSender, EmailTemplate};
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

    /// Base URL for verification links (e.g., `https://app.example.com`).
    pub base_url: String,

    /// Verification endpoint path (default: "/verify-email").
    pub verify_path: String,
}

impl Default for EmailVerificationConfig {
    fn default() -> Self {
        Self {
            token_ttl: Duration::hours(24),
            base_url: "http://localhost:3000".to_string(),
            verify_path: "/verify-email".to_string(),
        }
    }
}

impl EmailVerificationConfig {
    /// Create config with custom base URL.
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            ..Default::default()
        }
    }

    /// Build verification link from token.
    pub fn build_verification_link(&self, token: &str) -> String {
        format!("{}{}?token={}", self.base_url, self.verify_path, token)
    }
}

/// Email verification service.
///
/// Handles email verification flow:
/// 1. User registers → verification email sent with token
/// 2. User clicks link → token verified
/// 3. Account activated (email_verified = true)
pub struct EmailVerificationService<U: UserStore, R: ResetTokenStore, E: EmailSender> {
    user_store: Arc<U>,
    token_store: Arc<R>,
    email_sender: Arc<E>,
    config: EmailVerificationConfig,
}

impl<U: UserStore, R: ResetTokenStore, E: EmailSender> EmailVerificationService<U, R, E> {
    /// Create a new email verification service.
    pub fn new(
        user_store: Arc<U>,
        token_store: Arc<R>,
        email_sender: Arc<E>,
        config: EmailVerificationConfig,
    ) -> Self {
        Self {
            user_store,
            token_store,
            email_sender,
            config,
        }
    }

    /// Request email verification for a user.
    ///
    /// This method:
    /// 1. Finds user by email
    /// 2. Generates a secure verification token
    /// 3. Stores token hash in database
    /// 4. Sends verification email
    ///
    /// **Note**: Returns error if user not found or already verified.
    pub async fn request_verification(
        &self,
        request: EmailVerificationRequest,
    ) -> Result<(), AuthError> {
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

        // Build verification link and send email
        let verification_link = self.config.build_verification_link(&token);
        let expires_in = format!("{} hours", self.config.token_ttl.num_hours());

        let mut vars = HashMap::new();
        vars.insert("verification_link".to_string(), verification_link);
        vars.insert("expires_in".to_string(), expires_in);

        self.email_sender
            .send_template(&user.email, EmailTemplate::EmailVerification, vars)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to send verification email: {}", e)))?;

        Ok(())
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
    ) -> Result<(), AuthError> {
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
    use crate::notify::MockEmailSender;

    type TestService = EmailVerificationService<
        crate::store::PgUserStore,
        crate::store::PgResetTokenStore,
        MockEmailSender,
    >;

    #[test]
    fn test_email_verification_config_default() {
        let config = EmailVerificationConfig::default();
        assert_eq!(config.token_ttl.num_hours(), 24);
        assert_eq!(config.base_url, "http://localhost:3000");
        assert_eq!(config.verify_path, "/verify-email");
    }

    #[test]
    fn test_email_verification_config_with_base_url() {
        let config = EmailVerificationConfig::with_base_url("https://app.example.com");
        assert_eq!(config.base_url, "https://app.example.com");
        assert_eq!(config.token_ttl.num_hours(), 24);
    }

    #[test]
    fn test_build_verification_link() {
        let config = EmailVerificationConfig::with_base_url("https://app.example.com");
        let link = config.build_verification_link("abc123");
        assert_eq!(link, "https://app.example.com/verify-email?token=abc123");
    }

    #[test]
    fn test_generate_token() {
        let token1 = TestService::generate_token();
        let token2 = TestService::generate_token();

        // Tokens should be unique
        assert_ne!(token1, token2);

        // Tokens should be base64 URL-safe
        assert!(token1.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn test_hash_token() {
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
