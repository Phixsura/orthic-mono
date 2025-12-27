//! Key pair types and configuration for JWKS.

use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey};
use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::RsaPrivateKey;

use super::JwksError;

/// Configuration for key rotation.
#[derive(Debug, Clone)]
pub struct KeyRotationConfig {
    /// Interval between key rotations (default: 30 days).
    pub rotation_interval: Duration,

    /// Grace period to keep old keys valid (default: 7 days).
    pub grace_period: Duration,

    /// Algorithm to use for key generation (default: RS256).
    pub algorithm: Algorithm,
}

impl Default for KeyRotationConfig {
    fn default() -> Self {
        Self {
            rotation_interval: Duration::days(30),
            grace_period: Duration::days(7),
            algorithm: Algorithm::RS256,
        }
    }
}

/// A cryptographic key pair with metadata.
#[derive(Clone)]
pub struct KeyPair {
    /// Key ID (used in JWT header and JWKS).
    pub kid: String,

    /// Private key for signing.
    pub encoding_key: EncodingKey,

    /// Public key for verification.
    pub decoding_key: DecodingKey,

    /// Public key PEM (for JWKS generation).
    pub public_key_pem: String,

    /// When this key was created.
    pub created_at: DateTime<Utc>,

    /// When this key expires (created_at + rotation_interval + grace_period).
    pub expires_at: DateTime<Utc>,

    /// Algorithm used by this key.
    pub algorithm: Algorithm,
}

impl std::fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyPair")
            .field("kid", &self.kid)
            .field("created_at", &self.created_at)
            .field("expires_at", &self.expires_at)
            .field("algorithm", &self.algorithm)
            .finish_non_exhaustive()
    }
}

impl KeyPair {
    /// Generate a new RSA key pair with the specified parameters.
    pub fn generate_rsa(
        kid: String,
        created_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
        bits: usize,
    ) -> Result<Self, JwksError> {
        use rand::rngs::OsRng;

        // Generate RSA private key
        let private_key = RsaPrivateKey::new(&mut OsRng, bits)
            .map_err(|e| JwksError::ParseError(format!("RSA key generation failed: {}", e)))?;

        // Extract public key
        let public_key = private_key.to_public_key();

        // Convert to PEM format
        let private_pem = private_key
            .to_pkcs8_pem(LineEnding::LF)
            .map_err(|e| JwksError::ParseError(format!("Private key PEM encoding failed: {}", e)))?;

        let public_pem = public_key
            .to_public_key_pem(LineEnding::LF)
            .map_err(|e| JwksError::ParseError(format!("Public key PEM encoding failed: {}", e)))?;

        // Create jsonwebtoken keys
        let encoding_key = EncodingKey::from_rsa_pem(private_pem.as_bytes())
            .map_err(|e| JwksError::ParseError(format!("Encoding key creation failed: {}", e)))?;

        let decoding_key = DecodingKey::from_rsa_pem(public_pem.as_bytes())
            .map_err(|e| JwksError::ParseError(format!("Decoding key creation failed: {}", e)))?;

        Ok(Self {
            kid,
            encoding_key,
            decoding_key,
            public_key_pem: public_pem,
            created_at,
            expires_at,
            algorithm: Algorithm::RS256,
        })
    }

    /// Create a new RSA key pair for testing (uses fixed test key).
    #[cfg(test)]
    pub fn new_rsa_for_testing(kid: String, created_at: DateTime<Utc>, expires_at: DateTime<Utc>) -> Result<Self, JwksError> {
        // Use a fixed RSA key for testing
        let private_key_pem = include_bytes!("../../../tests/test_rsa_private.pem");
        let public_key_pem = include_bytes!("../../../tests/test_rsa_public.pem");

        let encoding_key = EncodingKey::from_rsa_pem(private_key_pem)
            .map_err(|e| JwksError::ParseError(e.to_string()))?;

        let decoding_key = DecodingKey::from_rsa_pem(public_key_pem)
            .map_err(|e| JwksError::ParseError(e.to_string()))?;

        Ok(Self {
            kid,
            encoding_key,
            decoding_key,
            public_key_pem: String::from_utf8_lossy(public_key_pem).to_string(),
            created_at,
            expires_at,
            algorithm: Algorithm::RS256,
        })
    }

    /// Check if this key is expired.
    pub fn is_expired(&self) -> bool {
        Utc::now() > self.expires_at
    }

    /// Check if this key is within grace period (not yet fully expired).
    pub fn is_in_grace_period(&self, rotation_interval: Duration) -> bool {
        let rotation_deadline = self.created_at + rotation_interval;
        Utc::now() > rotation_deadline && !self.is_expired()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_rotation_config_default() {
        let config = KeyRotationConfig::default();
        assert_eq!(config.rotation_interval.num_days(), 30);
        assert_eq!(config.grace_period.num_days(), 7);
        assert_eq!(config.algorithm, Algorithm::RS256);
    }

    #[test]
    fn test_key_pair_expiration() {
        let now = Utc::now();
        let expires_at = now + Duration::days(7);

        let key = KeyPair::new_rsa_for_testing(
            "test-key".to_string(),
            now,
            expires_at,
        ).unwrap();

        // Should not be expired initially
        assert!(!key.is_expired());

        // Test expired key
        let expired_key = KeyPair::new_rsa_for_testing(
            "expired-key".to_string(),
            now - Duration::days(10),
            now - Duration::days(1),
        ).unwrap();

        assert!(expired_key.is_expired());
    }

    #[test]
    fn test_key_pair_grace_period() {
        let now = Utc::now();
        let rotation_interval = Duration::days(30);
        let grace_period = Duration::days(7);

        // Key created 32 days ago (past rotation, within grace)
        let created_at = now - Duration::days(32);
        let expires_at = created_at + rotation_interval + grace_period;

        let key = KeyPair::new_rsa_for_testing(
            "grace-key".to_string(),
            created_at,
            expires_at,
        ).unwrap();

        assert!(key.is_in_grace_period(rotation_interval));
        assert!(!key.is_expired());
    }

    #[test]
    fn test_key_rotation_config_custom() {
        let config = KeyRotationConfig {
            rotation_interval: Duration::days(90),
            grace_period: Duration::days(14),
            algorithm: Algorithm::RS256,
        };

        assert_eq!(config.rotation_interval.num_days(), 90);
        assert_eq!(config.grace_period.num_days(), 14);
    }
}
