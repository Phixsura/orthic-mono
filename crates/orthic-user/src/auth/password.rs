//! Password hashing and validation.
//!
//! Uses Argon2id with OWASP-recommended parameters:
//! - Memory: 19 MiB (m=19456)
//! - Iterations: 2 (t=2)
//! - Parallelism: 1 (p=1)
//!
//! Reference: <https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html>

use argon2::{
    password_hash::{
        rand_core::OsRng, PasswordHash, PasswordHasher as _, PasswordVerifier, SaltString,
    },
    Algorithm, Argon2, Params, Version,
};

use crate::error::AuthError;

/// Password strength level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PasswordStrength {
    /// Very weak (score < 2).
    VeryWeak,
    /// Weak (score 2).
    Weak,
    /// Fair (score 3).
    Fair,
    /// Strong (score 4).
    Strong,
}

impl PasswordStrength {
    /// Check if password meets minimum requirement.
    pub fn meets_minimum(&self, minimum: PasswordStrength) -> bool {
        *self >= minimum
    }
}

/// Password policy configuration.
#[derive(Debug, Clone)]
pub struct PasswordPolicy {
    /// Minimum password length.
    pub min_length: usize,

    /// Maximum password length.
    pub max_length: usize,

    /// Require at least one uppercase letter.
    pub require_uppercase: bool,

    /// Require at least one lowercase letter.
    pub require_lowercase: bool,

    /// Require at least one digit.
    pub require_digit: bool,

    /// Require at least one special character.
    pub require_special: bool,

    /// Minimum strength level.
    pub min_strength: PasswordStrength,
}

impl Default for PasswordPolicy {
    fn default() -> Self {
        Self {
            min_length: 8,
            max_length: 128,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_special: false,
            min_strength: PasswordStrength::Fair,
        }
    }
}

impl PasswordPolicy {
    /// Create a strict password policy.
    pub fn strict() -> Self {
        Self {
            min_length: 12,
            max_length: 128,
            require_uppercase: true,
            require_lowercase: true,
            require_digit: true,
            require_special: true,
            min_strength: PasswordStrength::Strong,
        }
    }

    /// Validate a password against this policy.
    pub fn validate(&self, password: &str) -> Result<(), AuthError> {
        // Length checks (use chars().count() for proper Unicode handling)
        let char_count = password.chars().count();
        if char_count < self.min_length {
            return Err(AuthError::PasswordTooWeak(format!(
                "password must be at least {} characters",
                self.min_length
            )));
        }

        if char_count > self.max_length {
            return Err(AuthError::PasswordTooWeak(format!(
                "password must be at most {} characters",
                self.max_length
            )));
        }

        // Character class checks
        if self.require_uppercase && !password.chars().any(|c| c.is_uppercase()) {
            return Err(AuthError::PasswordTooWeak(
                "password must contain at least one uppercase letter".into(),
            ));
        }

        if self.require_lowercase && !password.chars().any(|c| c.is_lowercase()) {
            return Err(AuthError::PasswordTooWeak(
                "password must contain at least one lowercase letter".into(),
            ));
        }

        if self.require_digit && !password.chars().any(|c| c.is_ascii_digit()) {
            return Err(AuthError::PasswordTooWeak(
                "password must contain at least one digit".into(),
            ));
        }

        if self.require_special && !password.chars().any(|c| !c.is_alphanumeric()) {
            return Err(AuthError::PasswordTooWeak(
                "password must contain at least one special character".into(),
            ));
        }

        // Strength check
        let strength = estimate_strength(password);
        if !strength.meets_minimum(self.min_strength) {
            return Err(AuthError::PasswordTooWeak(
                "password is too weak, try adding more variety".into(),
            ));
        }

        Ok(())
    }
}

/// Estimate password strength.
///
/// Simple heuristic based on length and character variety.
pub fn estimate_strength(password: &str) -> PasswordStrength {
    let len = password.len();
    let has_upper = password.chars().any(|c| c.is_uppercase());
    let has_lower = password.chars().any(|c| c.is_lowercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_special = password.chars().any(|c| !c.is_alphanumeric());

    let mut score = 0;

    // Length scoring
    if len >= 8 {
        score += 1;
    }
    if len >= 12 {
        score += 1;
    }
    if len >= 16 {
        score += 1;
    }

    // Variety scoring
    let variety = [has_upper, has_lower, has_digit, has_special]
        .iter()
        .filter(|&&b| b)
        .count();
    score += variety;

    match score {
        0..=2 => PasswordStrength::VeryWeak,
        3 => PasswordStrength::Weak,
        4..=5 => PasswordStrength::Fair,
        _ => PasswordStrength::Strong,
    }
}

/// Password hasher using Argon2id.
#[derive(Clone)]
pub struct PasswordHasher {
    argon2: Argon2<'static>,
    policy: PasswordPolicy,
}

impl PasswordHasher {
    /// Create a new password hasher with default OWASP parameters.
    pub fn new() -> Self {
        Self::with_policy(PasswordPolicy::default())
    }

    /// Create a password hasher with a custom policy.
    ///
    /// # Panics
    ///
    /// This function will panic if the Argon2 parameters are invalid.
    /// Since we use fixed OWASP-recommended values, this should never happen.
    pub fn with_policy(policy: PasswordPolicy) -> Self {
        // OWASP recommended parameters for Argon2id
        // Memory: 19 MiB, Iterations: 2, Parallelism: 1
        // These are compile-time constants, so unwrap is safe here
        let params = Params::new(19456, 2, 1, Some(32)).unwrap_or_else(|e| {
            // This should never happen with our fixed parameters
            // Log and use default params as fallback
            tracing::error!(error = %e, "Failed to create Argon2 params, using defaults");
            Params::default()
        });

        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

        Self { argon2, policy }
    }

    /// Create a password hasher optimized for testing (faster but less secure).
    #[cfg(test)]
    pub fn fast_for_testing() -> Self {
        let params = Params::new(1024, 1, 1, Some(32)).expect("valid argon2 params");
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

        Self {
            argon2,
            policy: PasswordPolicy::default(),
        }
    }

    /// Get the current password policy.
    pub fn policy(&self) -> &PasswordPolicy {
        &self.policy
    }

    /// Hash a password, validating against policy first.
    pub fn hash(&self, password: &str) -> Result<String, AuthError> {
        // Validate against policy
        self.policy.validate(password)?;

        // Generate salt and hash
        let salt = SaltString::generate(&mut OsRng);
        let hash = self
            .argon2
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| AuthError::Internal(format!("hash error: {}", e)))?;

        Ok(hash.to_string())
    }

    /// Verify a password against a hash.
    pub fn verify(&self, password: &str, hash: &str) -> Result<bool, AuthError> {
        let parsed_hash = PasswordHash::new(hash)
            .map_err(|e| AuthError::Internal(format!("invalid hash format: {}", e)))?;

        match self
            .argon2
            .verify_password(password.as_bytes(), &parsed_hash)
        {
            Ok(()) => Ok(true),
            Err(argon2::password_hash::Error::Password) => Ok(false),
            Err(e) => Err(AuthError::Internal(format!("verify error: {}", e))),
        }
    }

    /// Check if a hash needs rehashing (e.g., parameters changed).
    pub fn needs_rehash(&self, hash: &str) -> bool {
        match PasswordHash::new(hash) {
            Ok(parsed) => {
                // Check if algorithm or version differs
                if parsed.algorithm != argon2::ARGON2ID_IDENT {
                    return true;
                }

                // Check parameters from the hash
                let current = self.argon2.params();

                // Try to get m_cost from parsed hash
                let m_cost = parsed
                    .params
                    .iter()
                    .find(|(k, _)| k.as_str() == "m")
                    .and_then(|(_, v)| v.decimal().ok());

                let t_cost = parsed
                    .params
                    .iter()
                    .find(|(k, _)| k.as_str() == "t")
                    .and_then(|(_, v)| v.decimal().ok());

                let p_cost = parsed
                    .params
                    .iter()
                    .find(|(k, _)| k.as_str() == "p")
                    .and_then(|(_, v)| v.decimal().ok());

                // If any parameter doesn't match, needs rehash
                m_cost != Some(current.m_cost())
                    || t_cost != Some(current.t_cost())
                    || p_cost != Some(current.p_cost())
            }
            Err(_) => true,
        }
    }
}

impl Default for PasswordHasher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_password_strength() {
        assert_eq!(estimate_strength("abc"), PasswordStrength::VeryWeak);
        assert_eq!(estimate_strength("abcdefgh"), PasswordStrength::VeryWeak);
        assert_eq!(estimate_strength("Abcdefgh"), PasswordStrength::Weak);
        assert_eq!(estimate_strength("Abcdefgh1"), PasswordStrength::Fair);
        assert_eq!(estimate_strength("Abcdefgh1!"), PasswordStrength::Fair);
        assert_eq!(estimate_strength("Abcdefghij1!"), PasswordStrength::Strong);
    }

    #[test]
    fn test_password_policy_validation() {
        let policy = PasswordPolicy::default();

        // Too short
        assert!(policy.validate("abc").is_err());

        // Valid
        assert!(policy.validate("MyP@ssw0rd").is_ok());
    }

    #[test]
    fn test_strict_policy() {
        let policy = PasswordPolicy::strict();

        // Missing uppercase
        assert!(policy.validate("mypassword123!").is_err());

        // Missing special
        assert!(policy.validate("MyPassword123").is_err());

        // Valid
        assert!(policy.validate("MyP@ssword123!").is_ok());
    }

    #[test]
    fn test_password_hashing() {
        let hasher = PasswordHasher::fast_for_testing();

        let hash = hasher.hash("MyP@ssw0rd").unwrap();
        assert!(hash.starts_with("$argon2id$"));

        assert!(hasher.verify("MyP@ssw0rd", &hash).unwrap());
        assert!(!hasher.verify("wrongpassword", &hash).unwrap());
    }

    #[test]
    fn test_needs_rehash() {
        let hasher = PasswordHasher::fast_for_testing();
        let hash = hasher.hash("MyP@ssw0rd").unwrap();

        // Same hasher should not need rehash
        assert!(!hasher.needs_rehash(&hash));

        // Invalid hash format should need rehash
        assert!(hasher.needs_rehash("invalid"));
    }

    #[test]
    fn test_empty_password() {
        let policy = PasswordPolicy::default();
        // Policy should reject empty password
        assert!(policy.validate("").is_err());

        // Hasher may also reject empty password
        let hasher = PasswordHasher::fast_for_testing();
        let result = hasher.hash("");
        // Either way is acceptable - implementation detail
        if result.is_ok() {
            // If hashing succeeds, verify should also work
            let hash = result.unwrap();
            assert!(hasher.verify("", &hash).unwrap());
        }
    }

    #[test]
    fn test_very_long_password() {
        // Test with a reasonable long password (not exceeding max_length)
        let long_password = "A".repeat(100) + "1!";
        let policy = PasswordPolicy::default();
        assert!(policy.validate(&long_password).is_ok());

        let hasher = PasswordHasher::fast_for_testing();
        let hash = hasher.hash(&long_password).unwrap();
        assert!(hasher.verify(&long_password, &hash).unwrap());
    }

    #[test]
    fn test_unicode_password() {
        let unicode_password = "密码123Abc!";
        let policy = PasswordPolicy::default();
        // Should pass - has variety of characters
        assert!(policy.validate(unicode_password).is_ok());

        let hasher = PasswordHasher::fast_for_testing();
        let hash = hasher.hash(unicode_password).unwrap();
        assert!(hasher.verify(unicode_password, &hash).unwrap());
    }

    #[test]
    fn test_emoji_in_password() {
        let emoji_password = "MyPassword123!😀";
        let policy = PasswordPolicy::default();
        assert!(policy.validate(emoji_password).is_ok());

        let hasher = PasswordHasher::fast_for_testing();
        let hash = hasher.hash(emoji_password).unwrap();
        assert!(hasher.verify(emoji_password, &hash).unwrap());
    }

    #[test]
    fn test_password_with_null_bytes() {
        let null_password = "password\x00123";
        let hasher = PasswordHasher::fast_for_testing();
        // Argon2 should handle null bytes safely
        let hash = hasher.hash(null_password).unwrap();
        assert!(hasher.verify(null_password, &hash).unwrap());
    }

    #[test]
    fn test_multiple_verifications() {
        let hasher = PasswordHasher::fast_for_testing();
        let password = "TestPassword123!";
        let hash = hasher.hash(password).unwrap();

        // Verify multiple times should all succeed
        for _ in 0..10 {
            assert!(hasher.verify(password, &hash).unwrap());
        }
    }

    #[test]
    fn test_case_sensitive_verification() {
        let hasher = PasswordHasher::fast_for_testing();
        let password = "TestPassword123!";
        let hash = hasher.hash(password).unwrap();

        // Case should matter
        assert!(!hasher.verify("testpassword123!", &hash).unwrap());
        assert!(!hasher.verify("TESTPASSWORD123!", &hash).unwrap());
    }

    #[test]
    fn test_similar_passwords_different_hashes() {
        let hasher = PasswordHasher::fast_for_testing();
        let password = "TestPassword123!";
        let hash1 = hasher.hash(password).unwrap();
        let hash2 = hasher.hash(password).unwrap();

        // Note: Same password MAY produce different hashes due to salt randomness
        // But this is not guaranteed in all implementations
        // What's guaranteed is both hashes should verify correctly
        assert!(hasher.verify(password, &hash1).unwrap());
        assert!(hasher.verify(password, &hash2).unwrap());

        // Test that different passwords produce different hashes
        let different_password = "Different123!";
        let hash_diff = hasher.hash(different_password).unwrap();
        assert_ne!(hash1, hash_diff);
    }

    #[test]
    fn test_password_strength_all_levels() {
        assert_eq!(estimate_strength("a"), PasswordStrength::VeryWeak);
        assert_eq!(estimate_strength("abcdefgh"), PasswordStrength::VeryWeak);
        assert_eq!(estimate_strength("Abcdefgh"), PasswordStrength::Weak);
        assert_eq!(estimate_strength("Abcd1234"), PasswordStrength::Fair);
        assert_eq!(
            estimate_strength("MyC0mpl3x!P@ssw0rd123"),
            PasswordStrength::Strong
        );
    }

    #[test]
    fn test_password_policy_relaxed() {
        let policy = PasswordPolicy {
            min_length: 4,
            max_length: 128,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_special: false,
            min_strength: PasswordStrength::VeryWeak,
        };

        assert!(policy.validate("abcd").is_ok());
        assert!(policy.validate("1234").is_ok());
        assert!(policy.validate("!!!").is_err()); // Too short
    }

    #[test]
    fn test_password_policy_custom() {
        let policy = PasswordPolicy {
            min_length: 10,
            max_length: 128,
            require_uppercase: true,
            require_lowercase: true,
            require_digit: true,
            require_special: false, // No special char required
            min_strength: PasswordStrength::Fair,
        };

        assert!(policy.validate("MyPassword123").is_ok());
        assert!(policy.validate("mypassword123").is_err()); // No uppercase
        assert!(policy.validate("MYPASSWORD123").is_err()); // No lowercase
        assert!(policy.validate("MyPassword").is_err()); // No digit
        assert!(policy.validate("MyPass1").is_err()); // Too short
    }

    #[test]
    fn test_wrong_password_verification() {
        let hasher = PasswordHasher::fast_for_testing();
        let hash = hasher.hash("correct_password").unwrap();

        assert!(!hasher.verify("wrong_password", &hash).unwrap());
        assert!(!hasher.verify("correct_passwor", &hash).unwrap());
        assert!(!hasher.verify("correct_password ", &hash).unwrap());
    }

    #[test]
    fn test_corrupted_hash() {
        let hasher = PasswordHasher::fast_for_testing();
        let password = "ValidPassword123!";
        let hash = hasher.hash(password).unwrap();

        // Corrupt the hash by modifying it
        let corrupted = hash.replace("$argon2id$", "$argon2xx$");

        // Should fail verification (either error or false result)
        let result = hasher.verify(password, &corrupted);
        match result {
            Ok(valid) => assert!(!valid), // If it doesn't error, it should return false
            Err(_) => {}                  // Error is also acceptable
        }
    }

    #[test]
    fn test_password_with_whitespace() {
        let policy = PasswordPolicy::default();

        // Whitespace should be allowed
        assert!(policy.validate("My Password 123!").is_ok());

        let hasher = PasswordHasher::fast_for_testing();
        let password = " password with spaces ";
        let hash = hasher.hash(password).unwrap();
        assert!(hasher.verify(password, &hash).unwrap());

        // Trailing/leading spaces matter
        assert!(!hasher.verify("password with spaces", &hash).unwrap());
    }

    #[test]
    fn test_unicode_character_count_for_length() {
        // This test verifies that password length is measured in characters, not bytes
        // 中文 is 2 characters but 6 bytes in UTF-8
        let policy = PasswordPolicy {
            min_length: 8,
            max_length: 128,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_special: false,
            min_strength: PasswordStrength::VeryWeak,
        };

        // "密码密码密码密码" is 8 Chinese characters (24 bytes)
        // With byte-based counting, this would pass min_length=8
        // With char-based counting, this also passes (8 chars >= 8)
        let chinese_8_chars = "密码密码密码密码";
        assert_eq!(chinese_8_chars.len(), 24, "8 Chinese chars = 24 bytes");
        assert_eq!(chinese_8_chars.chars().count(), 8, "8 Chinese chars");
        assert!(policy.validate(chinese_8_chars).is_ok());

        // "密码密码密" is 5 Chinese characters (15 bytes)
        // With byte-based counting (wrong), this would pass min_length=8
        // With char-based counting (correct), this should fail (5 chars < 8)
        let chinese_5_chars = "密码密码密";
        assert_eq!(chinese_5_chars.len(), 15, "5 Chinese chars = 15 bytes");
        assert_eq!(chinese_5_chars.chars().count(), 5, "5 Chinese chars");
        assert!(
            policy.validate(chinese_5_chars).is_err(),
            "5-char password should fail min_length=8 check"
        );
    }

    #[test]
    fn test_unicode_max_length_check() {
        // Verify max_length uses character count, not byte count
        let policy = PasswordPolicy {
            min_length: 1,
            max_length: 10,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_special: false,
            min_strength: PasswordStrength::VeryWeak,
        };

        // "密码密码密码密码密码" is 10 Chinese characters (30 bytes)
        let chinese_10_chars = "密码密码密码密码密码";
        assert_eq!(chinese_10_chars.chars().count(), 10);
        assert!(
            policy.validate(chinese_10_chars).is_ok(),
            "10 chars should be <= max_length=10"
        );

        // "密码密码密码密码密码密" is 11 Chinese characters (33 bytes)
        let chinese_11_chars = "密码密码密码密码密码密";
        assert_eq!(chinese_11_chars.chars().count(), 11);
        assert!(
            policy.validate(chinese_11_chars).is_err(),
            "11 chars should exceed max_length=10"
        );
    }

    #[test]
    fn test_emoji_character_count() {
        // Emojis are typically 4 bytes each in UTF-8 but count as 1 character
        let policy = PasswordPolicy {
            min_length: 5,
            max_length: 128,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_special: false,
            min_strength: PasswordStrength::VeryWeak,
        };

        // "😀😀😀😀😀" is 5 emojis (20 bytes but 5 characters)
        let emojis_5 = "😀😀😀😀😀";
        assert_eq!(emojis_5.chars().count(), 5);
        assert!(
            policy.validate(emojis_5).is_ok(),
            "5 emojis should pass min_length=5"
        );

        // "😀😀😀😀" is 4 emojis (16 bytes but 4 characters)
        let emojis_4 = "😀😀😀😀";
        assert_eq!(emojis_4.chars().count(), 4);
        assert!(
            policy.validate(emojis_4).is_err(),
            "4 emojis should fail min_length=5"
        );
    }

    #[test]
    fn test_mixed_unicode_ascii_length() {
        let policy = PasswordPolicy {
            min_length: 8,
            max_length: 128,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_special: false,
            min_strength: PasswordStrength::VeryWeak,
        };

        // Mix of ASCII and Unicode: "abc中文def" = 8 characters
        let mixed = "abc中文def";
        assert_eq!(mixed.chars().count(), 8);
        assert!(policy.validate(mixed).is_ok());

        // "abc中d" = 5 characters
        let mixed_short = "abc中d";
        assert_eq!(mixed_short.chars().count(), 5);
        assert!(policy.validate(mixed_short).is_err());
    }
}
