//! Phone verification service.
//!
//! Provides phone verification functionality:
//! - Generate and send verification codes (6-digit) via SMS
//! - Verify codes for phone-based authentication
//! - Rate limiting to prevent abuse
//! - Short expiration time (5 minutes)

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::AuthError;
use crate::notify::SmsSender;
use crate::store::{PhoneCodeStore, UserStore};

/// Phone verification code send request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendCodeRequest {
    /// Phone number in E.164 format (e.g., +1234567890).
    pub phone: String,
}

/// Phone verification code verify request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyCodeRequest {
    /// Phone number in E.164 format.
    pub phone: String,

    /// Verification code (6-digit).
    pub code: String,
}

/// Phone verification code (stored in database).
#[derive(Debug, Clone)]
pub struct PhoneCode {
    /// Code ID.
    pub id: String,

    /// Phone number.
    pub phone: String,

    /// Code hash (SHA256 of actual code).
    pub code_hash: String,

    /// Expiration time.
    pub expires_at: chrono::DateTime<chrono::Utc>,

    /// Verification time (None = not verified).
    pub verified_at: Option<chrono::DateTime<chrono::Utc>>,

    /// Failed verification attempts.
    pub attempts: i32,

    /// Created at.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Phone verification service configuration.
#[derive(Debug, Clone)]
pub struct PhoneVerificationConfig {
    /// Code expiration duration (default: 5 minutes).
    pub code_ttl: Duration,

    /// Rate limit: minimum interval between code sends (default: 60 seconds).
    pub send_interval: Duration,

    /// Maximum verification attempts before code invalidation (default: 3).
    pub max_attempts: i32,
}

impl Default for PhoneVerificationConfig {
    fn default() -> Self {
        Self {
            code_ttl: Duration::minutes(5),
            send_interval: Duration::seconds(60),
            max_attempts: 3,
        }
    }
}

/// Phone verification service.
///
/// Handles phone verification flow:
/// 1. User requests code → SMS sent with 6-digit code
/// 2. User enters code → code verified
/// 3. Phone verified (phone_verified = true) or login succeeds
pub struct PhoneVerificationService<U: UserStore, P: PhoneCodeStore, S: SmsSender> {
    user_store: Arc<U>,
    code_store: Arc<P>,
    sms_sender: Arc<S>,
    config: PhoneVerificationConfig,
}

impl<U: UserStore, P: PhoneCodeStore, S: SmsSender> PhoneVerificationService<U, P, S> {
    /// Create a new phone verification service.
    pub fn new(
        user_store: Arc<U>,
        code_store: Arc<P>,
        sms_sender: Arc<S>,
        config: PhoneVerificationConfig,
    ) -> Self {
        Self {
            user_store,
            code_store,
            sms_sender,
            config,
        }
    }

    /// Send verification code to phone.
    ///
    /// This method:
    /// 1. Validates phone number format
    /// 2. Checks rate limiting (60s interval)
    /// 3. Generates 6-digit verification code
    /// 4. Stores code hash in database
    /// 5. Sends SMS with verification code
    pub async fn send_code(&self, request: SendCodeRequest) -> Result<(), AuthError> {
        // Validate phone format (E.164: +[country code][subscriber number])
        // Must start with +, be 10-15 chars total, and rest must be digits
        if !Self::is_valid_e164(&request.phone) {
            return Err(AuthError::InvalidPhoneFormat);
        }

        // Check rate limiting: find most recent code for this phone
        if let Some(recent_code) = self.code_store.find_recent(&request.phone).await? {
            let time_since_last = Utc::now() - recent_code.created_at;
            if time_since_last < self.config.send_interval {
                return Err(AuthError::PhoneCodeRateLimited);
            }
        }

        // Generate verification code
        let code = Self::generate_code();
        let code_hash = Self::hash_code(&code);
        let expires_at = Utc::now() + self.config.code_ttl;

        // Store code in database
        self.code_store
            .create(crate::store::CreatePhoneCode {
                phone: request.phone.clone(),
                code_hash,
                expires_at,
            })
            .await?;

        // Send SMS with verification code
        self.sms_sender
            .send_verification_code(&request.phone, &code)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to send SMS: {}", e)))?;

        Ok(())
    }

    /// Verify phone code.
    ///
    /// This method:
    /// 1. Finds code by phone number
    /// 2. Verifies code not expired
    /// 3. Checks attempt limit
    /// 4. Verifies code matches
    /// 5. Marks code as verified
    /// 6. Optionally updates user phone_verified status
    pub async fn verify_code(&self, request: VerifyCodeRequest) -> Result<(), AuthError> {
        // Find most recent unverified code for this phone
        let phone_code = self
            .code_store
            .find_recent(&request.phone)
            .await?
            .ok_or(AuthError::PhoneCodeInvalid)?;

        // Check if already verified
        if phone_code.verified_at.is_some() {
            return Err(AuthError::PhoneCodeAlreadyUsed);
        }

        // Check expiration
        if Utc::now() > phone_code.expires_at {
            return Err(AuthError::PhoneCodeExpired);
        }

        // Check attempt limit
        if phone_code.attempts >= self.config.max_attempts {
            return Err(AuthError::PhoneCodeMaxAttemptsExceeded);
        }

        // Verify code
        let code_hash = Self::hash_code(&request.code);
        if code_hash != phone_code.code_hash {
            // Increment failed attempts
            self.code_store.increment_attempts(&phone_code.id).await?;
            return Err(AuthError::PhoneCodeInvalid);
        }

        // Mark code as verified
        self.code_store.mark_as_verified(&phone_code.id).await?;

        // Update user phone_verified if user exists
        if let Some(user) = self.user_store.get_by_phone(&request.phone).await? {
            if !user.phone_verified {
                self.user_store
                    .verify_phone(&user.id)
                    .await
                    .map_err(|_| AuthError::Internal("Failed to verify phone".into()))?;
            }
        }

        Ok(())
    }

    // Helper methods

    /// Validate E.164 phone number format.
    ///
    /// E.164 format: +[country code][subscriber number]
    /// - Must start with '+'
    /// - Total length: 10-15 characters (including '+')
    /// - All characters after '+' must be digits
    fn is_valid_e164(phone: &str) -> bool {
        if !phone.starts_with('+') {
            return false;
        }

        let digits = &phone[1..];

        // E.164: 1-3 digit country code + subscriber number
        // Total digits: 9-14 (so total length with + is 10-15)
        if digits.len() < 9 || digits.len() > 14 {
            return false;
        }

        // All remaining characters must be digits
        digits.chars().all(|c| c.is_ascii_digit())
    }

    /// Generate a 6-digit verification code.
    ///
    /// SECURITY (LOW-001 fix): Uses CSPRNG (OsRng) for security-sensitive random values.
    /// Required for SOC2, GDPR, and 等保 compliance.
    pub fn generate_code() -> String {
        use rand::rngs::OsRng;
        use rand::Rng;
        let mut rng = OsRng;
        format!("{:06}", rng.gen_range(0..1000000))
    }

    /// Hash code for secure storage (SHA256).
    pub fn hash_code(code: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(code.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::MockSmsSender;

    type TestService = PhoneVerificationService<
        crate::store::PgUserStore,
        crate::store::PgPhoneCodeStore,
        MockSmsSender,
    >;

    #[test]
    fn test_phone_verification_config_default() {
        let config = PhoneVerificationConfig::default();
        assert_eq!(config.code_ttl.num_minutes(), 5);
        assert_eq!(config.send_interval.num_seconds(), 60);
        assert_eq!(config.max_attempts, 3);
    }

    #[test]
    fn test_generate_code() {
        let code1 = TestService::generate_code();
        let code2 = TestService::generate_code();

        // Codes should be 6 digits
        assert_eq!(code1.len(), 6);
        assert_eq!(code2.len(), 6);

        // Codes should be numeric
        assert!(code1.chars().all(|c| c.is_ascii_digit()));
        assert!(code2.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn test_hash_code() {
        let code = "123456";
        let hash1 = TestService::hash_code(code);
        let hash2 = TestService::hash_code(code);

        // Same code should produce same hash
        assert_eq!(hash1, hash2);

        // Different code should produce different hash
        let hash3 = TestService::hash_code("654321");
        assert_ne!(hash1, hash3);

        // Hash should be hex string
        assert!(hash1.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_send_code_request_serialization() {
        let request = SendCodeRequest {
            phone: "+1234567890".to_string(),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("+1234567890"));

        let deserialized: SendCodeRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.phone, "+1234567890");
    }

    #[test]
    fn test_verify_code_request_serialization() {
        let request = VerifyCodeRequest {
            phone: "+1234567890".to_string(),
            code: "123456".to_string(),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("+1234567890"));
        assert!(json.contains("123456"));
    }

    #[test]
    fn test_is_valid_e164() {
        // Valid E.164 numbers
        assert!(TestService::is_valid_e164("+1234567890")); // US 10 digits
        assert!(TestService::is_valid_e164("+14155551234")); // US 11 digits
        assert!(TestService::is_valid_e164("+8613812345678")); // China 13 digits
        assert!(TestService::is_valid_e164("+44123456789")); // UK 10 digits

        // Invalid: missing +
        assert!(!TestService::is_valid_e164("1234567890"));

        // Invalid: too short (less than 9 digits)
        assert!(!TestService::is_valid_e164("+12345678")); // 8 digits

        // Invalid: too long (more than 14 digits)
        assert!(!TestService::is_valid_e164("+123456789012345")); // 15 digits

        // Invalid: contains non-digits
        assert!(!TestService::is_valid_e164("+1234567890a"));
        assert!(!TestService::is_valid_e164("+1234-567-890"));
        assert!(!TestService::is_valid_e164("+1 234 567 890"));
    }
}
