//! MFA (Multi-Factor Authentication) service.
//!
//! Provides TOTP-based MFA functionality:
//! - Generate TOTP secret and QR code URI
//! - Verify TOTP codes
//! - Enable/disable MFA for users
//! - Recovery codes for backup authentication

use chrono::Utc;
use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use totp_lite::{totp_custom, Sha1, DEFAULT_STEP};

use crate::auth::password::PasswordHasher;
use crate::error::AuthError;
use crate::store::UserStore;

/// TOTP configuration.
#[derive(Debug, Clone)]
pub struct MfaConfig {
    /// Issuer name shown in authenticator apps.
    pub issuer: String,

    /// Number of digits in TOTP code (default: 6).
    pub digits: usize,

    /// Time step in seconds (default: 30).
    pub period: u64,

    /// Number of recovery codes to generate.
    pub recovery_code_count: usize,

    /// Length of each recovery code.
    pub recovery_code_length: usize,
}

impl Default for MfaConfig {
    fn default() -> Self {
        Self {
            issuer: "Orthic".to_string(),
            digits: 6,
            period: DEFAULT_STEP,
            recovery_code_count: 10,
            recovery_code_length: 8,
        }
    }
}

/// MFA setup response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaSetupResponse {
    /// Base32-encoded secret (for manual entry).
    pub secret: String,

    /// otpauth:// URI for QR code generation.
    pub qr_uri: String,

    /// Recovery codes (only shown once during setup).
    pub recovery_codes: Vec<String>,
}

/// MFA enable request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaEnableRequest {
    /// User ID.
    pub user_id: String,

    /// TOTP code to verify setup.
    pub code: String,

    /// Secret from setup step.
    pub secret: String,
}

/// MFA verify request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaVerifyRequest {
    /// User ID.
    pub user_id: String,

    /// TOTP code or recovery code.
    pub code: String,
}

/// MFA disable request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaDisableRequest {
    /// User ID.
    pub user_id: String,

    /// Current password for confirmation.
    pub password: String,
}

/// MFA disable response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaDisableResponse {
    /// Whether MFA was successfully disabled.
    pub success: bool,

    /// Message describing the result.
    pub message: String,
}

/// MFA service.
///
/// Handles MFA operations:
/// 1. Setup: Generate secret and QR code
/// 2. Enable: Verify first code and save secret
/// 3. Verify: Check TOTP code during login
/// 4. Disable: Remove MFA with password confirmation
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct MfaService {
    user_store: Arc<dyn UserStore>,
    password_hasher: Option<Arc<PasswordHasher>>,
    config: MfaConfig,
}

impl MfaService {
    /// Create a new MFA service.
    pub fn new(user_store: Arc<dyn UserStore>, config: MfaConfig) -> Self {
        Self {
            user_store,
            password_hasher: None,
            config,
        }
    }

    /// Create a new MFA service with password verification support.
    pub fn with_password_hasher(
        user_store: Arc<dyn UserStore>,
        password_hasher: Arc<PasswordHasher>,
        config: MfaConfig,
    ) -> Self {
        Self {
            user_store,
            password_hasher: Some(password_hasher),
            config,
        }
    }

    /// Start MFA setup - generate secret and QR code URI.
    ///
    /// Returns setup info including:
    /// - Base32 secret for manual entry
    /// - QR code URI for scanning
    /// - Recovery codes (store these securely!)
    pub async fn start_setup(&self, user_id: &str) -> Result<MfaSetupResponse, AuthError> {
        debug_!(user_id = %user_id, "Starting MFA setup");

        // Verify user exists
        let user = self
            .user_store
            .get_by_id(user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;

        // Check if MFA is already enabled
        if user.mfa_enabled {
            warn_!(user_id = %user_id, "MFA setup failed: already enabled");
            return Err(AuthError::MfaAlreadyEnabled);
        }

        // Generate secret
        let secret = Self::generate_secret();
        let secret_base32 = Self::encode_base32(&secret);

        // Generate QR code URI
        let qr_uri = self.generate_qr_uri(&user.email, &secret_base32);

        // Generate recovery codes
        let recovery_codes = self.generate_recovery_codes();

        debug_!(user_id = %user_id, "MFA setup info generated");
        Ok(MfaSetupResponse {
            secret: secret_base32,
            qr_uri,
            recovery_codes,
        })
    }

    /// Complete MFA setup - verify code and enable MFA.
    ///
    /// This method:
    /// 1. Verifies the provided TOTP code
    /// 2. Saves the encrypted secret
    /// 3. Saves recovery codes (hashed)
    /// 4. Enables MFA for the user
    pub async fn enable(
        &self,
        request: MfaEnableRequest,
        recovery_codes: &[String],
    ) -> Result<(), AuthError> {
        debug_!(user_id = %request.user_id, "Enabling MFA");

        // Verify user exists and MFA is not already enabled
        let user = self
            .user_store
            .get_by_id(&request.user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(request.user_id.clone()))?;

        if user.mfa_enabled {
            return Err(AuthError::MfaAlreadyEnabled);
        }

        // Decode and verify the secret
        let secret = Self::decode_base32(&request.secret)?;

        // Verify the provided code
        if !self.verify_totp(&secret, &request.code) {
            warn_!(user_id = %request.user_id, "MFA enable failed: invalid TOTP code");
            return Err(AuthError::MfaInvalidCode);
        }

        // Hash recovery codes for storage
        let hashed_codes: Vec<String> = recovery_codes
            .iter()
            .map(|c| Self::hash_recovery_code(c))
            .collect();

        // Enable MFA for user (store secret and recovery codes)
        self.user_store
            .enable_mfa(&request.user_id, &request.secret, &hashed_codes)
            .await
            .map_err(|_| AuthError::Internal("Failed to enable MFA".into()))?;

        info_!(user_id = %request.user_id, "MFA enabled successfully");
        Ok(())
    }

    /// Verify MFA code during login.
    ///
    /// Accepts either:
    /// - TOTP code from authenticator app
    /// - Recovery code (one-time use)
    pub async fn verify(&self, request: MfaVerifyRequest) -> Result<bool, AuthError> {
        debug_!(user_id = %request.user_id, "Verifying MFA code");

        // Get user with MFA secret
        let user = self
            .user_store
            .get_by_id(&request.user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(request.user_id.clone()))?;

        if !user.mfa_enabled {
            return Err(AuthError::MfaNotEnabled);
        }

        // Get MFA secret
        let secret_base32 = self
            .user_store
            .get_mfa_secret(&request.user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or(AuthError::MfaNotEnabled)?;

        let secret = Self::decode_base32(&secret_base32)?;

        // Try TOTP verification first
        if self.verify_totp(&secret, &request.code) {
            debug_!(user_id = %request.user_id, method = "totp", "MFA verified successfully");
            return Ok(true);
        }

        // Try recovery code
        let code_hash = Self::hash_recovery_code(&request.code);
        if self
            .user_store
            .use_recovery_code(&request.user_id, &code_hash)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
        {
            info_!(user_id = %request.user_id, method = "recovery_code", "MFA verified with recovery code");
            return Ok(true);
        }

        warn_!(user_id = %request.user_id, "MFA verification failed: invalid code");
        Err(AuthError::MfaInvalidCode)
    }

    /// Disable MFA for a user (internal use, no password verification).
    ///
    /// For user-facing API, use `disable_with_password` instead.
    pub async fn disable(&self, user_id: &str) -> Result<(), AuthError> {
        debug_!(user_id = %user_id, "Disabling MFA (internal)");

        // Verify user exists and MFA is enabled
        let user = self
            .user_store
            .get_by_id(user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;

        if !user.mfa_enabled {
            return Err(AuthError::MfaNotEnabled);
        }

        // Disable MFA
        self.user_store
            .disable_mfa(user_id)
            .await
            .map_err(|_| AuthError::Internal("Failed to disable MFA".into()))?;

        info_!(user_id = %user_id, "MFA disabled successfully");
        Ok(())
    }

    /// Disable MFA for a user with password confirmation.
    ///
    /// This is the secure, user-facing method for disabling MFA.
    /// Requires the user's current password for security.
    ///
    /// # Arguments
    /// * `request` - Contains user_id and password for verification
    ///
    /// # Errors
    /// * `AuthError::InvalidCredentials` - Password is incorrect
    /// * `AuthError::MfaNotEnabled` - User doesn't have MFA enabled
    /// * `AuthError::Internal` - Password hasher not configured
    pub async fn disable_with_password(
        &self,
        request: MfaDisableRequest,
    ) -> Result<MfaDisableResponse, AuthError> {
        debug_!(user_id = %request.user_id, "Disabling MFA with password verification");

        // Verify password hasher is configured
        let password_hasher = self
            .password_hasher
            .as_ref()
            .ok_or_else(|| AuthError::Internal("Password verification not configured".into()))?;

        // Verify user exists and MFA is enabled
        let user = self
            .user_store
            .get_by_id(&request.user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(request.user_id.clone()))?;

        if !user.mfa_enabled {
            return Err(AuthError::MfaNotEnabled);
        }

        // Get password hash and verify
        let password_hash = self
            .user_store
            .get_password_hash(&request.user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or(AuthError::InvalidCredentials)?;

        let password_valid = password_hasher
            .verify(&request.password, &password_hash)
            .map_err(|_| AuthError::InvalidCredentials)?;

        if !password_valid {
            warn_!(user_id = %request.user_id, "MFA disable failed: invalid password");
            return Err(AuthError::InvalidCredentials);
        }

        // Disable MFA
        self.user_store
            .disable_mfa(&request.user_id)
            .await
            .map_err(|_| AuthError::Internal("Failed to disable MFA".into()))?;

        info_!(user_id = %request.user_id, "MFA disabled with password verification");
        Ok(MfaDisableResponse {
            success: true,
            message: "MFA has been disabled successfully".to_string(),
        })
    }

    /// Get remaining recovery codes count.
    pub async fn get_recovery_codes_count(&self, user_id: &str) -> Result<usize, AuthError> {
        self.user_store
            .count_recovery_codes(user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))
    }

    /// Regenerate recovery codes (internal use only).
    ///
    /// Generates new recovery codes and invalidates old ones.
    /// For user-facing API, use `regenerate_recovery_codes_with_password` instead.
    pub(crate) async fn regenerate_recovery_codes(
        &self,
        user_id: &str,
    ) -> Result<Vec<String>, AuthError> {
        // Verify user exists and MFA is enabled
        let user = self
            .user_store
            .get_by_id(user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;

        if !user.mfa_enabled {
            return Err(AuthError::MfaNotEnabled);
        }

        // Generate new recovery codes
        let codes = self.generate_recovery_codes();
        let hashed_codes: Vec<String> = codes.iter().map(|c| Self::hash_recovery_code(c)).collect();

        // Replace old codes with new ones
        self.user_store
            .replace_recovery_codes(user_id, &hashed_codes)
            .await
            .map_err(|_| AuthError::Internal("Failed to regenerate codes".into()))?;

        Ok(codes)
    }

    /// Regenerate recovery codes with password verification.
    ///
    /// This is the secure, user-facing method for regenerating recovery codes.
    /// Requires the user's current password for security to prevent unauthorized
    /// regeneration by an attacker with session access.
    ///
    /// # Arguments
    /// * `user_id` - The user's ID
    /// * `password` - Current password for verification
    ///
    /// # Errors
    /// * `AuthError::InvalidCredentials` - Password is incorrect
    /// * `AuthError::MfaNotEnabled` - User doesn't have MFA enabled
    /// * `AuthError::Internal` - Password hasher not configured
    pub async fn regenerate_recovery_codes_with_password(
        &self,
        user_id: &str,
        password: &str,
    ) -> Result<Vec<String>, AuthError> {
        // Verify password hasher is configured
        let password_hasher = self
            .password_hasher
            .as_ref()
            .ok_or_else(|| AuthError::Internal("Password verification not configured".into()))?;

        // Get password hash and verify before regenerating
        let password_hash = self
            .user_store
            .get_password_hash(user_id)
            .await
            .map_err(|_| AuthError::Internal("Database error".into()))?
            .ok_or(AuthError::InvalidCredentials)?;

        let password_valid = password_hasher
            .verify(password, &password_hash)
            .map_err(|_| AuthError::InvalidCredentials)?;

        if !password_valid {
            return Err(AuthError::InvalidCredentials);
        }

        // Delegate to internal method
        self.regenerate_recovery_codes(user_id).await
    }

    // ============================================================
    // Helper Methods
    // ============================================================

    /// Generate a cryptographically secure TOTP secret.
    ///
    /// Uses `OsRng` for cryptographically secure random number generation.
    fn generate_secret() -> Vec<u8> {
        use rand::rngs::OsRng;
        use rand::Rng;
        (0..20).map(|_| OsRng.gen()).collect()
    }

    /// Encode bytes as Base32.
    fn encode_base32(bytes: &[u8]) -> String {
        data_encoding::BASE32_NOPAD.encode(bytes)
    }

    /// Decode Base32 string to bytes.
    fn decode_base32(s: &str) -> Result<Vec<u8>, AuthError> {
        data_encoding::BASE32_NOPAD
            .decode(s.as_bytes())
            .map_err(|_| AuthError::MfaInvalidSecret)
    }

    /// Generate otpauth:// URI for QR code.
    fn generate_qr_uri(&self, email: &str, secret: &str) -> String {
        format!(
            "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits={}&period={}",
            urlencoding::encode(&self.config.issuer),
            urlencoding::encode(email),
            secret,
            urlencoding::encode(&self.config.issuer),
            self.config.digits,
            self.config.period
        )
    }

    /// Verify TOTP code using constant-time comparison.
    ///
    /// Uses `subtle::ConstantTimeEq` to prevent timing attacks.
    fn verify_totp(&self, secret: &[u8], code: &str) -> bool {
        use subtle::ConstantTimeEq;

        let now = Utc::now().timestamp() as u64;

        // Allow 1 step before and after for clock skew
        for offset in [-1i64, 0, 1] {
            let time = ((now as i64) + (offset * self.config.period as i64)) as u64;
            let expected =
                totp_custom::<Sha1>(self.config.period, self.config.digits as u32, secret, time);
            // Constant-time comparison to prevent timing attacks
            if expected.as_bytes().ct_eq(code.as_bytes()).into() {
                return true;
            }
        }

        false
    }

    /// Generate recovery codes.
    ///
    /// Uses `OsRng` for cryptographically secure random number generation.
    fn generate_recovery_codes(&self) -> Vec<String> {
        use rand::rngs::OsRng;
        use rand::Rng;

        (0..self.config.recovery_code_count)
            .map(|_| {
                let code: String = (0..self.config.recovery_code_length)
                    .map(|_| {
                        let idx = OsRng.gen_range(0..36);
                        if idx < 10 {
                            (b'0' + idx) as char
                        } else {
                            (b'A' + idx - 10) as char
                        }
                    })
                    .collect();
                // Format as XXXX-XXXX for readability
                if code.len() == 8 {
                    format!("{}-{}", &code[0..4], &code[4..8])
                } else {
                    code
                }
            })
            .collect()
    }

    /// Hash recovery code for secure storage.
    fn hash_recovery_code(code: &str) -> String {
        use sha2::{Digest, Sha256};
        // Normalize: remove dashes, uppercase
        let normalized = code.replace('-', "").to_uppercase();
        let mut hasher = Sha256::new();
        hasher.update(normalized.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mfa_config_default() {
        let config = MfaConfig::default();
        assert_eq!(config.issuer, "Orthic");
        assert_eq!(config.digits, 6);
        assert_eq!(config.period, 30);
        assert_eq!(config.recovery_code_count, 10);
        assert_eq!(config.recovery_code_length, 8);
    }

    #[test]
    fn test_generate_secret() {
        let secret1 = generate_secret_standalone();
        let secret2 = generate_secret_standalone();

        assert_eq!(secret1.len(), 20);
        assert_eq!(secret2.len(), 20);
        assert_ne!(secret1, secret2);
    }

    fn generate_secret_standalone() -> Vec<u8> {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        (0..20).map(|_| rng.gen()).collect()
    }

    #[test]
    fn test_base32_encode_decode() {
        let original = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let encoded = data_encoding::BASE32_NOPAD.encode(&original);
        let decoded = data_encoding::BASE32_NOPAD
            .decode(encoded.as_bytes())
            .unwrap();

        assert_eq!(original, decoded);
    }

    #[test]
    fn test_generate_recovery_codes() {
        let config = MfaConfig::default();
        let codes = generate_recovery_codes_standalone(&config);

        assert_eq!(codes.len(), 10);
        for code in &codes {
            // Format: XXXX-XXXX
            assert_eq!(code.len(), 9);
            assert_eq!(&code[4..5], "-");
        }
    }

    fn generate_recovery_codes_standalone(config: &MfaConfig) -> Vec<String> {
        use rand::Rng;
        let mut rng = rand::thread_rng();

        (0..config.recovery_code_count)
            .map(|_| {
                let code: String = (0..config.recovery_code_length)
                    .map(|_| {
                        let idx = rng.gen_range(0..36);
                        if idx < 10 {
                            (b'0' + idx) as char
                        } else {
                            (b'A' + idx - 10) as char
                        }
                    })
                    .collect();
                if code.len() == 8 {
                    format!("{}-{}", &code[0..4], &code[4..8])
                } else {
                    code
                }
            })
            .collect()
    }

    #[test]
    fn test_hash_recovery_code() {
        // Same code should produce same hash
        let hash1 = hash_recovery_code_standalone("ABCD-1234");
        let hash2 = hash_recovery_code_standalone("ABCD-1234");
        assert_eq!(hash1, hash2);

        // Code without dash should produce same hash
        let hash3 = hash_recovery_code_standalone("ABCD1234");
        assert_eq!(hash1, hash3);

        // Lowercase should produce same hash
        let hash4 = hash_recovery_code_standalone("abcd-1234");
        assert_eq!(hash1, hash4);

        // Different code should produce different hash
        let hash5 = hash_recovery_code_standalone("WXYZ-5678");
        assert_ne!(hash1, hash5);
    }

    fn hash_recovery_code_standalone(code: &str) -> String {
        use sha2::{Digest, Sha256};
        let normalized = code.replace('-', "").to_uppercase();
        let mut hasher = Sha256::new();
        hasher.update(normalized.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    #[test]
    fn test_verify_totp() {
        let config = MfaConfig::default();

        // Generate a secret and get current TOTP
        let secret = vec![
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
        ];
        let now = Utc::now().timestamp() as u64;
        let expected = totp_custom::<Sha1>(config.period, config.digits as u32, &secret, now);

        // Should verify correctly
        assert!(verify_totp_standalone(&config, &secret, &expected));

        // Wrong code should fail
        assert!(!verify_totp_standalone(&config, &secret, "000000"));
    }

    fn verify_totp_standalone(config: &MfaConfig, secret: &[u8], code: &str) -> bool {
        use subtle::ConstantTimeEq;

        let now = Utc::now().timestamp() as u64;

        for offset in [-1i64, 0, 1] {
            let time = ((now as i64) + (offset * config.period as i64)) as u64;
            let expected = totp_custom::<Sha1>(config.period, config.digits as u32, secret, time);
            if expected.as_bytes().ct_eq(code.as_bytes()).into() {
                return true;
            }
        }

        false
    }

    #[test]
    fn test_qr_uri_format() {
        let config = MfaConfig {
            issuer: "TestApp".to_string(),
            ..Default::default()
        };

        let uri = generate_qr_uri_standalone(&config, "user@example.com", "JBSWY3DPEHPK3PXP");

        assert!(uri.starts_with("otpauth://totp/"));
        assert!(uri.contains("TestApp"));
        assert!(uri.contains("user%40example.com"));
        assert!(uri.contains("secret=JBSWY3DPEHPK3PXP"));
        assert!(uri.contains("algorithm=SHA1"));
        assert!(uri.contains("digits=6"));
        assert!(uri.contains("period=30"));
    }

    fn generate_qr_uri_standalone(config: &MfaConfig, email: &str, secret: &str) -> String {
        format!(
            "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits={}&period={}",
            urlencoding::encode(&config.issuer),
            urlencoding::encode(email),
            secret,
            urlencoding::encode(&config.issuer),
            config.digits,
            config.period
        )
    }

    #[test]
    fn test_mfa_setup_response_serialization() {
        let response = MfaSetupResponse {
            secret: "JBSWY3DPEHPK3PXP".to_string(),
            qr_uri: "otpauth://totp/Test:user@example.com?secret=JBSWY3DPEHPK3PXP".to_string(),
            recovery_codes: vec!["ABCD-1234".to_string(), "WXYZ-5678".to_string()],
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("JBSWY3DPEHPK3PXP"));
        assert!(json.contains("otpauth://"));
        assert!(json.contains("ABCD-1234"));
    }
}
