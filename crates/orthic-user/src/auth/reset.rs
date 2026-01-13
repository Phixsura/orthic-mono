//! Password reset service.
//!
//! Provides secure password reset functionality:
//! - Generate reset tokens with expiration
//! - Send reset emails (integration point for email service)
//! - Verify reset tokens
//! - Update passwords securely
//! - Revoke all sessions after password change

use chrono::{DateTime, Duration, Utc};
use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::auth::password::{PasswordHasher, PasswordPolicy};
use crate::error::AuthError;
use crate::store::{CreateResetToken, ResetTokenStore, SessionStore, UserStore};

/// Password reset request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetRequest {
    /// User email address.
    pub email: String,
}

/// Password reset confirmation request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetConfirmRequest {
    /// Reset token (from email link).
    pub token: String,

    /// New password.
    pub new_password: String,
}

/// Password reset token (stored in database).
#[derive(Debug, Clone)]
pub struct ResetToken {
    /// Token ID.
    pub id: String,

    /// User ID.
    pub user_id: String,

    /// Token hash (SHA256 of actual token, for secure storage).
    pub token_hash: String,

    /// Expiration time.
    pub expires_at: DateTime<Utc>,

    /// Whether token has been used.
    pub used_at: Option<DateTime<Utc>>,

    /// Created at.
    pub created_at: DateTime<Utc>,
}

/// Password reset service configuration.
#[derive(Debug, Clone)]
pub struct PasswordResetConfig {
    /// Token expiration duration (default: 1 hour).
    pub token_ttl: Duration,

    /// Password policy for validation.
    pub password_policy: PasswordPolicy,
}

impl Default for PasswordResetConfig {
    fn default() -> Self {
        Self {
            token_ttl: Duration::hours(1),
            password_policy: PasswordPolicy::default(),
        }
    }
}

/// Password reset service.
///
/// Handles secure password reset flow:
/// 1. User requests reset → email sent with token
/// 2. User clicks link → token verified
/// 3. User enters new password → password updated, sessions revoked
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct PasswordResetService {
    user_store: Arc<dyn UserStore>,
    session_store: Arc<dyn SessionStore>,
    reset_token_store: Arc<dyn ResetTokenStore>,
    password_hasher: Arc<PasswordHasher>,
    config: PasswordResetConfig,
}

impl PasswordResetService {
    /// Create a new password reset service.
    pub fn new(
        user_store: Arc<dyn UserStore>,
        session_store: Arc<dyn SessionStore>,
        reset_token_store: Arc<dyn ResetTokenStore>,
        password_hasher: Arc<PasswordHasher>,
        config: PasswordResetConfig,
    ) -> Self {
        Self {
            user_store,
            session_store,
            reset_token_store,
            password_hasher,
            config,
        }
    }

    /// Request password reset for a user.
    ///
    /// This method:
    /// 1. Finds user by email
    /// 2. Generates a secure reset token
    /// 3. Stores token hash in database
    /// 4. Returns token for email sending
    ///
    /// **Note**: Always returns success to avoid user enumeration.
    /// Actual token is only generated if user exists.
    pub async fn request_reset(
        &self,
        request: PasswordResetRequest,
    ) -> Result<Option<String>, AuthError> {
        debug_!(email = %request.email, "Processing password reset request");

        // Find user by email
        let user = match self.user_store.get_by_email(&request.email).await {
            Ok(Some(user)) => user,
            Ok(None) => {
                // User not found - don't leak this information
                // Return success but no token
                debug_!(email = %request.email, "Password reset: user not found (no token generated)");
                return Ok(None);
            }
            Err(_) => return Err(AuthError::Internal("Database error".into())),
        };

        // Check if user account is active
        if user.deleted_at.is_some() {
            // Deleted user - don't leak this information
            debug_!(user_id = %user.id, "Password reset: deleted user (no token generated)");
            return Ok(None);
        }

        // Generate reset token
        let token = Self::generate_token();
        let token_hash = Self::hash_token(&token);
        let expires_at = Utc::now() + self.config.token_ttl;

        // Store token hash in database
        self.reset_token_store
            .create(CreateResetToken {
                user_id: user.id.clone(),
                token_hash,
                expires_at,
            })
            .await?;

        info_!(user_id = %user.id, "Password reset token generated");
        // Return the actual token (not the hash) for email sending
        Ok(Some(token))
    }

    /// Confirm password reset with token and new password.
    ///
    /// This method:
    /// 1. Verifies token (not expired, not used)
    /// 2. Validates new password strength
    /// 3. Updates user password
    /// 4. Marks token as used
    /// 5. Revokes all user sessions (force re-login)
    pub async fn confirm_reset(
        &self,
        request: PasswordResetConfirmRequest,
    ) -> Result<(), AuthError> {
        debug_!("Processing password reset confirmation");

        // Hash token for lookup
        let token_hash = Self::hash_token(&request.token);

        // Find reset token by hash
        let reset_token = self
            .reset_token_store
            .find_by_hash(&token_hash)
            .await?
            .ok_or(AuthError::InvalidResetToken)?;

        // Verify token not expired
        if Utc::now() > reset_token.expires_at {
            warn_!(user_id = %reset_token.user_id, "Password reset failed: token expired");
            return Err(AuthError::PasswordResetExpired);
        }

        // Verify token not already used
        if reset_token.used_at.is_some() {
            warn_!(user_id = %reset_token.user_id, "Password reset failed: token already used");
            return Err(AuthError::ResetTokenUsed);
        }

        // Validate new password
        self.config
            .password_policy
            .validate(&request.new_password)?;

        // Hash new password
        let password_hash = self.password_hasher.hash(&request.new_password)?;

        // Update user password
        self.user_store
            .update_password(&reset_token.user_id, &password_hash)
            .await
            .map_err(|_| AuthError::Internal("Failed to update password".into()))?;

        // Mark token as used
        self.reset_token_store.mark_as_used(&reset_token.id).await?;

        // Revoke all user sessions (force re-login)
        // This is a security best practice after password change
        self.session_store
            .revoke_all_for_user(&reset_token.user_id)
            .await?;

        info_!(user_id = %reset_token.user_id, "Password reset completed, all sessions revoked");
        Ok(())
    }

    /// Verify a reset token without consuming it.
    ///
    /// Used to check if a token is valid before showing password reset form.
    pub async fn verify_token(&self, token: &str) -> Result<bool, AuthError> {
        let token_hash = Self::hash_token(token);

        let reset_token = self.reset_token_store.find_by_hash(&token_hash).await?;

        Ok(match reset_token {
            Some(token) => token.used_at.is_none() && Utc::now() <= token.expires_at,
            None => false,
        })
    }

    // Helper methods

    /// Generate a cryptographically secure reset token.
    ///
    /// Uses `OsRng` for cryptographically secure random number generation.
    pub fn generate_token() -> String {
        use rand::rngs::OsRng;
        use rand::Rng;
        let bytes: Vec<u8> = (0..32).map(|_| OsRng.gen()).collect();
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
    fn test_password_reset_config_default() {
        let config = PasswordResetConfig::default();
        assert_eq!(config.token_ttl.num_hours(), 1);
        assert_eq!(config.password_policy.min_length, 8);
    }

    #[test]
    fn test_generate_token() {
        let token1 = PasswordResetService::generate_token();
        let token2 = PasswordResetService::generate_token();

        // Tokens should be unique
        assert_ne!(token1, token2);

        // Tokens should be base64 URL-safe
        assert!(token1
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn test_hash_token() {
        let token = "test_token_123";
        let hash1 = PasswordResetService::hash_token(token);
        let hash2 = PasswordResetService::hash_token(token);

        // Same token should produce same hash
        assert_eq!(hash1, hash2);

        // Different token should produce different hash
        let hash3 = PasswordResetService::hash_token("different_token");
        assert_ne!(hash1, hash3);

        // Hash should be hex string
        assert!(hash1.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_password_reset_request_serialization() {
        let request = PasswordResetRequest {
            email: "user@example.com".to_string(),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("user@example.com"));

        let deserialized: PasswordResetRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.email, "user@example.com");
    }

    #[test]
    fn test_password_reset_confirm_request_serialization() {
        let request = PasswordResetConfirmRequest {
            token: "test_token".to_string(),
            new_password: "new_password123".to_string(),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("test_token"));
        assert!(json.contains("new_password123"));
    }

    #[test]
    fn test_base64_url_encode() {
        let data = b"hello world";
        let encoded = base64_url_encode(data);

        // Should not contain +, /, or =
        assert!(!encoded.contains('+'));
        assert!(!encoded.contains('/'));
        assert!(!encoded.contains('='));

        // Should be URL-safe
        assert!(encoded
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_'));
    }
}
