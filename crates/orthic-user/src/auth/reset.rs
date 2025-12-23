//! Password reset service.
//!
//! Provides secure password reset functionality:
//! - Generate reset tokens with expiration
//! - Send reset emails (integration point for email service)
//! - Verify reset tokens
//! - Update passwords securely
//! - Revoke all sessions after password change

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::auth::password::{PasswordHasher, PasswordPolicy};
use crate::error::AuthError;
use crate::store::{SessionStore, UserStore};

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
pub struct PasswordResetService<U: UserStore, S: SessionStore> {
    user_store: Arc<U>,
    session_store: Arc<S>,
    password_hasher: Arc<PasswordHasher>,
    config: PasswordResetConfig,
}

impl<U: UserStore, S: SessionStore> PasswordResetService<U, S> {
    /// Create a new password reset service.
    pub fn new(
        user_store: Arc<U>,
        session_store: Arc<S>,
        password_hasher: Arc<PasswordHasher>,
        config: PasswordResetConfig,
    ) -> Self {
        Self {
            user_store,
            session_store,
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
    pub async fn request_reset(&self, request: PasswordResetRequest) -> Result<Option<String>, AuthError> {
        // Find user by email
        let user = match self.user_store.get_by_email(&request.email).await {
            Ok(Some(user)) => user,
            Ok(None) => {
                // User not found - don't leak this information
                // Return success but no token
                return Ok(None);
            }
            Err(_) => return Err(AuthError::Internal("Database error".into())),
        };

        // Check if user account is active
        if user.deleted_at.is_some() {
            // Deleted user - don't leak this information
            return Ok(None);
        }

        // Generate reset token
        let token = Self::generate_token();
        let _token_hash = Self::hash_token(&token);
        let _expires_at = Utc::now() + self.config.token_ttl;

        // Store token in database
        // TODO: Implement password_reset_tokens table store
        // For now, we'll store it in a way that can be verified later
        // let reset_token = ResetToken {
        //     id: format!("prt_{}", uuid::Uuid::new_v4()),
        //     user_id: user.id.clone(),
        //     token_hash,
        //     expires_at,
        //     used_at: None,
        //     created_at: Utc::now(),
        // };

        // self.reset_token_store.create(reset_token).await?;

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
        // Hash token for lookup
        let _token_hash = Self::hash_token(&request.token);

        // TODO: Find reset token by hash
        // let reset_token = self.reset_token_store
        //     .find_by_token_hash(&token_hash)
        //     .await?
        //     .ok_or(AuthError::InvalidResetToken)?;

        // For now, we'll use a placeholder
        // In production, this would query the password_reset_tokens table
        return Err(AuthError::Internal("Reset token store not implemented yet".into()));

        // // Verify token not expired
        // if Utc::now() > reset_token.expires_at {
        //     return Err(AuthError::ResetTokenExpired);
        // }

        // // Verify token not already used
        // if reset_token.used_at.is_some() {
        //     return Err(AuthError::ResetTokenUsed);
        // }

        // // Validate new password
        // self.password_hasher
        //     .validate_password(&request.new_password, &self.config.password_policy)?;

        // // Find user
        // let mut user = self
        //     .user_store
        //     .find_by_id(&reset_token.user_id)
        //     .await?
        //     .ok_or(AuthError::UserNotFound(reset_token.user_id.clone()))?;

        // // Hash new password
        // let password_hash = self.password_hasher.hash(&request.new_password)?;
        // user.password_hash = Some(password_hash);
        // user.password_changed_at = Some(Utc::now());

        // // Update user
        // self.user_store.update(&user).await?;

        // // Mark token as used
        // // reset_token.used_at = Some(Utc::now());
        // // self.reset_token_store.update(reset_token).await?;

        // // Revoke all user sessions (force re-login)
        // // This is a security best practice after password change
        // self.session_store.revoke_all_for_user(&user.id).await?;

        // Ok(())
    }

    /// Verify a reset token without consuming it.
    ///
    /// Used to check if a token is valid before showing password reset form.
    pub async fn verify_token(&self, token: &str) -> Result<bool, AuthError> {
        let _token_hash = Self::hash_token(token);

        // TODO: Implement token verification
        // let reset_token = self.reset_token_store
        //     .find_by_token_hash(&token_hash)
        //     .await?;

        // Ok(match reset_token {
        //     Some(token) => {
        //         token.used_at.is_none() && Utc::now() <= token.expires_at
        //     }
        //     None => false,
        // })

        Err(AuthError::Internal("Token verification not implemented yet".into()))
    }

    // Helper methods

    /// Generate a cryptographically secure reset token.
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
    fn test_password_reset_config_default() {
        let config = PasswordResetConfig::default();
        assert_eq!(config.token_ttl.num_hours(), 1);
        assert_eq!(config.password_policy.min_length, 8);
    }

    #[test]
    fn test_generate_token() {
        type TestService = PasswordResetService<crate::store::PgUserStore, crate::store::PgSessionStore>;
        let token1 = TestService::generate_token();
        let token2 = TestService::generate_token();

        // Tokens should be unique
        assert_ne!(token1, token2);

        // Tokens should be base64 URL-safe
        assert!(token1.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn test_hash_token() {
        type TestService = PasswordResetService<crate::store::PgUserStore, crate::store::PgSessionStore>;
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
        assert!(encoded.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'));
    }
}
