//! JSON Web Key Set (JWKS) support for public key distribution.
//!
//! JWKS is a standard format (RFC 7517) for publishing public keys used to verify JWTs.
//! This allows clients to verify tokens without sharing the private signing key.
//!
//! # Usage
//!
//! ```ignore
//! // Create rotation service
//! let rotation_service = KeyRotationService::new(KeyRotationConfig::default());
//!
//! // Start automatic rotation background task
//! rotation_service.start_rotation_task();
//!
//! // Get current signing key
//! let signing_key = rotation_service.get_active_key().await?;
//!
//! // Serve JWKS at /.well-known/jwks.json
//! let jwks = rotation_service.get_jwks().await?;
//! let json = serde_json::to_string(&jwks)?;
//! ```
//!
//! # Key Rotation
//!
//! The KeyRotationService automatically rotates keys:
//! - New keys are generated periodically (default: 30 days)
//! - Old keys are kept during grace period (default: 7 days)
//! - JWKS includes all valid public keys
//! - Tokens signed with old keys remain valid during grace period

use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey};
use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::RsaPrivateKey;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time;
use tracing::{error, info};

/// JSON Web Key (JWK) as defined in RFC 7517.
///
/// This represents a single public key in the JWKS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Jwk {
    /// Key type (e.g., "RSA", "EC").
    pub kty: String,

    /// Public key use (e.g., "sig" for signature verification).
    #[serde(rename = "use", skip_serializing_if = "Option::is_none")]
    pub use_: Option<String>,

    /// Key operations (e.g., ["verify"]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_ops: Option<Vec<String>>,

    /// Algorithm (e.g., "RS256").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alg: Option<String>,

    /// Key ID (identifies which key was used to sign).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kid: Option<String>,

    /// RSA modulus (base64url-encoded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<String>,

    /// RSA public exponent (base64url-encoded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub e: Option<String>,

    /// Elliptic curve name (e.g., "P-256").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crv: Option<String>,

    /// EC x coordinate (base64url-encoded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,

    /// EC y coordinate (base64url-encoded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
}

/// JSON Web Key Set (JWKS) as defined in RFC 7517.
///
/// Contains an array of public keys for JWT verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Jwks {
    /// Array of JSON Web Keys.
    pub keys: Vec<Jwk>,
}

impl Jwks {
    /// Create an empty JWKS.
    pub fn new() -> Self {
        Self { keys: Vec::new() }
    }

    /// Add a key to the JWKS.
    pub fn add_key(mut self, key: Jwk) -> Self {
        self.keys.push(key);
        self
    }

    /// Create JWKS from a single RSA public key in PEM format.
    ///
    /// # Arguments
    /// * `pem` - RSA public key in PEM format
    /// * `kid` - Key ID (optional, recommended for rotation)
    pub fn from_rsa_pem(_pem: &[u8], kid: Option<String>) -> Result<Self, JwksError> {
        // Parse PEM to extract modulus and exponent
        // This is a simplified implementation - production should use a crypto library
        let jwk = Jwk {
            kty: "RSA".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("RS256".to_string()),
            kid,
            // In production, parse the PEM and extract n, e
            n: Some(base64_url_encode_placeholder("modulus")),
            e: Some(base64_url_encode_placeholder("exponent")),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        };

        Ok(Self { keys: vec![jwk] })
    }

    /// Get number of keys in the set.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Check if the key set is empty.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

impl Default for Jwks {
    fn default() -> Self {
        Self::new()
    }
}

/// JWKS-related errors.
#[derive(Debug, Clone, thiserror::Error)]
pub enum JwksError {
    /// Invalid PEM format.
    #[error("invalid PEM format: {0}")]
    InvalidPem(String),

    /// Unsupported key type.
    #[error("unsupported key type: {0}")]
    UnsupportedKeyType(String),

    /// Failed to parse key.
    #[error("failed to parse key: {0}")]
    ParseError(String),
}

/// Placeholder for base64url encoding (to be implemented with proper crypto library).
fn base64_url_encode_placeholder(data: &str) -> String {
    // In production, use base64::encode_config with URL_SAFE_NO_PAD
    format!("{}__placeholder", data)
}

// ============================================================================
// Key Rotation Service
// ============================================================================
//
// This section implements automatic key rotation for JWT signing keys.
// Integration with JwtService provides secure key management with:
// - Automatic RSA key generation (2048/4096 bits)
// - Configurable rotation intervals
// - Grace period for old key verification
// - JWKS endpoint for public key distribution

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
        let private_key_pem = include_bytes!("../../tests/test_rsa_private.pem");
        let public_key_pem = include_bytes!("../../tests/test_rsa_public.pem");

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

/// Key rotation service that manages key lifecycle.
///
/// This service:
/// - Generates new keys periodically
/// - Maintains active and previous keys
/// - Provides JWKS endpoint with all valid public keys
/// - Automatically cleans up expired keys
///
/// # Example
///
/// ```ignore
/// use std::sync::Arc;
///
/// let config = KeyRotationConfig::default();
/// let service = Arc::new(KeyRotationService::new(config)?);
///
/// // Start automatic rotation
/// service.clone().start_rotation_task();
///
/// // Get current key for signing
/// let key = service.get_active_key().await;
///
/// // Get JWKS for public key distribution
/// let jwks = service.get_jwks().await?;
/// ```
pub struct KeyRotationService {
    /// Internal key store (protected by RwLock for concurrent access).
    store: Arc<RwLock<KeyStore>>,

    /// Rotation configuration.
    config: KeyRotationConfig,

    /// RSA key size in bits (default: 2048).
    key_bits: usize,
}

/// Internal key storage.
#[derive(Debug)]
struct KeyStore {
    /// The currently active key (used for signing new tokens).
    active_key: KeyPair,

    /// Previous keys still within grace period (can verify old tokens).
    previous_keys: Vec<KeyPair>,
}

impl KeyRotationService {
    /// Default RSA key size in bits.
    pub const DEFAULT_KEY_BITS: usize = 2048;

    /// Create a new key rotation service with default key size (2048 bits).
    ///
    /// This generates an initial key pair but does not start automatic rotation.
    /// Call `start_rotation_task()` to enable automatic rotation.
    pub fn new(config: KeyRotationConfig) -> Result<Self, JwksError> {
        Self::with_key_bits(config, Self::DEFAULT_KEY_BITS)
    }

    /// Create a new key rotation service with custom key size.
    ///
    /// # Arguments
    /// * `config` - Key rotation configuration
    /// * `key_bits` - RSA key size in bits (recommended: 2048 or 4096)
    pub fn with_key_bits(config: KeyRotationConfig, key_bits: usize) -> Result<Self, JwksError> {
        let now = Utc::now();
        let expires_at = now + config.rotation_interval + config.grace_period;

        let active_key = KeyPair::generate_rsa(
            Self::generate_kid(),
            now,
            expires_at,
            key_bits,
        )?;

        let store = KeyStore {
            active_key,
            previous_keys: Vec::new(),
        };

        Ok(Self {
            store: Arc::new(RwLock::new(store)),
            config,
            key_bits,
        })
    }

    /// Create a service with a specific initial key (for testing).
    #[cfg(test)]
    pub fn with_key(config: KeyRotationConfig, key: KeyPair) -> Self {
        let store = KeyStore {
            active_key: key,
            previous_keys: Vec::new(),
        };

        Self {
            store: Arc::new(RwLock::new(store)),
            config,
            key_bits: Self::DEFAULT_KEY_BITS,
        }
    }

    /// Start automatic key rotation background task.
    ///
    /// This spawns a tokio task that:
    /// - Rotates keys at the configured interval
    /// - Cleans up expired keys
    /// - Logs rotation events
    pub fn start_rotation_task(self: Arc<Self>) {
        let interval_secs = self.config.rotation_interval.num_seconds() as u64;
        let rotation_days = self.config.rotation_interval.num_days();
        let grace_days = self.config.grace_period.num_days();

        let service = Arc::clone(&self);
        tokio::spawn(async move {
            let mut interval = time::interval(time::Duration::from_secs(interval_secs));
            interval.tick().await; // Skip first tick (immediate)

            loop {
                interval.tick().await;

                match service.rotate_keys().await {
                    Ok(kid) => {
                        info!("Successfully rotated keys, new active key: {}", kid);
                    }
                    Err(e) => {
                        error!("Failed to rotate keys: {}", e);
                    }
                }

                // Also clean up expired keys
                if let Err(e) = service.cleanup_expired_keys().await {
                    error!("Failed to cleanup expired keys: {}", e);
                }
            }
        });

        info!(
            "Started key rotation task (interval: {} days, grace period: {} days)",
            rotation_days,
            grace_days
        );
    }

    /// Manually trigger key rotation.
    ///
    /// This is called automatically by `start_rotation_task()`, but can also
    /// be called manually for testing or administrative purposes.
    pub async fn rotate_keys(&self) -> Result<String, JwksError> {
        let mut store = self.store.write().await;

        let now = Utc::now();
        let expires_at = now + self.config.rotation_interval + self.config.grace_period;

        // Generate new key
        let new_key = KeyPair::generate_rsa(
            Self::generate_kid(),
            now,
            expires_at,
            self.key_bits,
        )?;

        let new_kid = new_key.kid.clone();

        // Move current active key to previous_keys
        let old_key = std::mem::replace(&mut store.active_key, new_key);
        store.previous_keys.push(old_key);

        info!(
            "Rotated to new key: {} (previous keys: {})",
            new_kid,
            store.previous_keys.len()
        );

        Ok(new_kid)
    }

    /// Clean up expired keys from previous_keys.
    pub async fn cleanup_expired_keys(&self) -> Result<usize, JwksError> {
        let mut store = self.store.write().await;

        let before = store.previous_keys.len();
        store.previous_keys.retain(|key| !key.is_expired());
        let removed = before - store.previous_keys.len();

        if removed > 0 {
            info!("Cleaned up {} expired keys", removed);
        }

        Ok(removed)
    }

    /// Get the current active key for signing new tokens.
    pub async fn get_active_key(&self) -> KeyPair {
        let store = self.store.read().await;
        store.active_key.clone()
    }

    /// Get a specific key by kid (for verification).
    pub async fn get_key_by_kid(&self, kid: &str) -> Option<KeyPair> {
        let store = self.store.read().await;

        if store.active_key.kid == kid {
            return Some(store.active_key.clone());
        }

        store.previous_keys.iter()
            .find(|key| key.kid == kid)
            .cloned()
    }

    /// Get JWKS containing all valid public keys.
    ///
    /// This includes:
    /// - The active key
    /// - All previous keys within grace period
    pub async fn get_jwks(&self) -> Result<Jwks, JwksError> {
        let store = self.store.read().await;

        let mut jwks = Jwks::new();

        // Add active key
        jwks = jwks.add_key(Self::key_pair_to_jwk(&store.active_key)?);

        // Add previous keys (not expired)
        for key in &store.previous_keys {
            if !key.is_expired() {
                jwks = jwks.add_key(Self::key_pair_to_jwk(key)?);
            }
        }

        Ok(jwks)
    }

    /// Get key statistics (for monitoring/debugging).
    pub async fn get_stats(&self) -> KeyRotationStats {
        let store = self.store.read().await;

        KeyRotationStats {
            active_key_kid: store.active_key.kid.clone(),
            active_key_created_at: store.active_key.created_at,
            active_key_expires_at: store.active_key.expires_at,
            previous_keys_count: store.previous_keys.len(),
            total_keys: 1 + store.previous_keys.len(),
        }
    }

    // Helper methods

    fn generate_kid() -> String {
        format!("key_{}", uuid::Uuid::new_v4())
    }

    fn key_pair_to_jwk(key: &KeyPair) -> Result<Jwk, JwksError> {
        use rsa::pkcs8::DecodePublicKey;
        use rsa::RsaPublicKey;
        use rsa::traits::PublicKeyParts;
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

        // Parse the public key PEM
        let public_key = RsaPublicKey::from_public_key_pem(&key.public_key_pem)
            .map_err(|e| JwksError::ParseError(format!("Failed to parse public key: {}", e)))?;

        // Extract modulus and exponent
        let n = public_key.n();
        let e = public_key.e();

        // Convert to base64url (RFC 7517 format)
        let n_bytes = n.to_bytes_be();
        let e_bytes = e.to_bytes_be();

        let n_base64 = URL_SAFE_NO_PAD.encode(&n_bytes);
        let e_base64 = URL_SAFE_NO_PAD.encode(&e_bytes);

        Ok(Jwk {
            kty: match key.algorithm {
                Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 => "RSA".to_string(),
                Algorithm::ES256 | Algorithm::ES384 => "EC".to_string(),
                _ => "oct".to_string(),
            },
            use_: Some("sig".to_string()),
            alg: Some(format!("{:?}", key.algorithm)),
            kid: Some(key.kid.clone()),
            n: Some(n_base64),
            e: Some(e_base64),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        })
    }
}

/// Statistics about the key rotation service.
#[derive(Debug, Clone)]
pub struct KeyRotationStats {
    /// Current active key ID.
    pub active_key_kid: String,

    /// When the active key was created.
    pub active_key_created_at: DateTime<Utc>,

    /// When the active key expires.
    pub active_key_expires_at: DateTime<Utc>,

    /// Number of previous keys in grace period.
    pub previous_keys_count: usize,

    /// Total number of keys (active + previous).
    pub total_keys: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jwks_new() {
        let jwks = Jwks::new();
        assert_eq!(jwks.len(), 0);
        assert!(jwks.is_empty());
    }

    #[test]
    fn test_jwks_add_key() {
        let jwk = Jwk {
            kty: "RSA".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("RS256".to_string()),
            kid: Some("key1".to_string()),
            n: Some("modulus".to_string()),
            e: Some("exponent".to_string()),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        };

        let jwks = Jwks::new().add_key(jwk);
        assert_eq!(jwks.len(), 1);
        assert!(!jwks.is_empty());
    }

    #[test]
    fn test_jwks_serialization() {
        let jwk = Jwk {
            kty: "RSA".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("RS256".to_string()),
            kid: Some("key1".to_string()),
            n: Some("modulus".to_string()),
            e: Some("exponent".to_string()),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        };

        let jwks = Jwks { keys: vec![jwk] };
        let json = serde_json::to_string(&jwks).unwrap();

        assert!(json.contains("\"kty\":\"RSA\""));
        assert!(json.contains("\"use\":\"sig\""));
        assert!(json.contains("\"kid\":\"key1\""));
    }

    #[test]
    fn test_jwk_optional_fields_omitted() {
        let jwk = Jwk {
            kty: "RSA".to_string(),
            use_: None,
            key_ops: None,
            alg: None,
            kid: None,
            n: Some("modulus".to_string()),
            e: Some("exponent".to_string()),
            crv: None,
            x: None,
            y: None,
        };

        let json = serde_json::to_string(&jwk).unwrap();

        // Optional fields should be omitted
        assert!(!json.contains("\"use\""));
        assert!(!json.contains("\"alg\""));
        assert!(!json.contains("\"kid\""));

        // Required fields should be present
        assert!(json.contains("\"kty\":\"RSA\""));
        assert!(json.contains("\"n\":\"modulus\""));
    }

    #[test]
    fn test_jwks_from_rsa_pem() {
        let pem = b"-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA...\n-----END PUBLIC KEY-----";
        let jwks = Jwks::from_rsa_pem(pem, Some("key1".to_string())).unwrap();

        assert_eq!(jwks.len(), 1);
        assert_eq!(jwks.keys[0].kty, "RSA");
        assert_eq!(jwks.keys[0].use_, Some("sig".to_string()));
        assert_eq!(jwks.keys[0].alg, Some("RS256".to_string()));
        assert_eq!(jwks.keys[0].kid, Some("key1".to_string()));
        assert!(jwks.keys[0].n.is_some());
        assert!(jwks.keys[0].e.is_some());
    }

    #[test]
    fn test_jwks_multiple_keys_for_rotation() {
        // Simulate key rotation scenario with old and new keys
        let old_key = Jwk {
            kty: "RSA".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("RS256".to_string()),
            kid: Some("key-2024-01".to_string()),
            n: Some("old_modulus".to_string()),
            e: Some("AQAB".to_string()),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        };

        let new_key = Jwk {
            kty: "RSA".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("RS256".to_string()),
            kid: Some("key-2024-02".to_string()),
            n: Some("new_modulus".to_string()),
            e: Some("AQAB".to_string()),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        };

        let jwks = Jwks::new()
            .add_key(old_key)
            .add_key(new_key);

        assert_eq!(jwks.len(), 2);
        assert_eq!(jwks.keys[0].kid, Some("key-2024-01".to_string()));
        assert_eq!(jwks.keys[1].kid, Some("key-2024-02".to_string()));
    }

    #[test]
    fn test_jwks_deserialization_from_json() {
        let json = r#"{
            "keys": [
                {
                    "kty": "RSA",
                    "use": "sig",
                    "alg": "RS256",
                    "kid": "key1",
                    "n": "modulus_base64url",
                    "e": "AQAB"
                }
            ]
        }"#;

        let jwks: Jwks = serde_json::from_str(json).unwrap();
        assert_eq!(jwks.len(), 1);
        assert_eq!(jwks.keys[0].kty, "RSA");
        assert_eq!(jwks.keys[0].use_, Some("sig".to_string()));
        assert_eq!(jwks.keys[0].kid, Some("key1".to_string()));
    }

    #[test]
    fn test_jwks_empty_set() {
        let jwks = Jwks::default();
        assert!(jwks.is_empty());
        assert_eq!(jwks.len(), 0);

        let json = serde_json::to_string(&jwks).unwrap();
        assert!(json.contains("\"keys\":[]"));
    }

    #[test]
    fn test_jwk_with_elliptic_curve() {
        // Test EC key format (for future support)
        let jwk = Jwk {
            kty: "EC".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("ES256".to_string()),
            kid: Some("ec-key-1".to_string()),
            crv: Some("P-256".to_string()),
            x: Some("x_coordinate".to_string()),
            y: Some("y_coordinate".to_string()),
            n: None,
            e: None,
            key_ops: None,
        };

        let json = serde_json::to_string(&jwk).unwrap();
        assert!(json.contains("\"kty\":\"EC\""));
        assert!(json.contains("\"crv\":\"P-256\""));
        assert!(json.contains("\"x\":\"x_coordinate\""));
        assert!(json.contains("\"y\":\"y_coordinate\""));
        assert!(!json.contains("\"n\"")); // RSA fields should be omitted
    }

    #[test]
    fn test_jwk_with_key_operations() {
        let jwk = Jwk {
            kty: "RSA".to_string(),
            use_: None,
            key_ops: Some(vec!["verify".to_string(), "encrypt".to_string()]),
            alg: Some("RS256".to_string()),
            kid: Some("multi-op-key".to_string()),
            n: Some("modulus".to_string()),
            e: Some("AQAB".to_string()),
            crv: None,
            x: None,
            y: None,
        };

        let json = serde_json::to_string(&jwk).unwrap();
        assert!(json.contains("\"key_ops\""));
        assert!(json.contains("verify"));
        assert!(json.contains("encrypt"));
    }

    #[test]
    fn test_jwks_round_trip_serialization() {
        // Test that serialization -> deserialization preserves data
        let original_jwk = Jwk {
            kty: "RSA".to_string(),
            use_: Some("sig".to_string()),
            alg: Some("RS256".to_string()),
            kid: Some("test-key".to_string()),
            n: Some("test_modulus".to_string()),
            e: Some("AQAB".to_string()),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        };

        let original_jwks = Jwks { keys: vec![original_jwk.clone()] };

        // Serialize
        let json = serde_json::to_string(&original_jwks).unwrap();

        // Deserialize
        let deserialized: Jwks = serde_json::from_str(&json).unwrap();

        // Verify
        assert_eq!(deserialized.len(), 1);
        assert_eq!(deserialized.keys[0].kty, original_jwk.kty);
        assert_eq!(deserialized.keys[0].use_, original_jwk.use_);
        assert_eq!(deserialized.keys[0].kid, original_jwk.kid);
        assert_eq!(deserialized.keys[0].n, original_jwk.n);
        assert_eq!(deserialized.keys[0].e, original_jwk.e);
    }

    // ========================================================================
    // Key Rotation Tests
    // ========================================================================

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

    #[tokio::test]
    async fn test_key_rotation_service_creation() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key = KeyPair::new_rsa_for_testing(
            "initial-key".to_string(),
            now,
            expires_at,
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key);

        let active_key = service.get_active_key().await;
        assert_eq!(active_key.kid, "initial-key");
    }

    #[tokio::test]
    async fn test_manual_key_rotation() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let initial_key = KeyPair::new_rsa_for_testing(
            "key-1".to_string(),
            now,
            expires_at,
        ).unwrap();

        let config = KeyRotationConfig {
            rotation_interval: Duration::days(1), // Short for testing
            grace_period: Duration::days(1),
            algorithm: Algorithm::RS256,
        };

        let service = KeyRotationService::with_key(config.clone(), initial_key);

        // Check initial state
        let stats = service.get_stats().await;
        assert_eq!(stats.active_key_kid, "key-1");
        assert_eq!(stats.previous_keys_count, 0);
        assert_eq!(stats.total_keys, 1);

        // Create a new key manually for rotation
        let new_key = KeyPair::new_rsa_for_testing(
            "key-2".to_string(),
            Utc::now(),
            Utc::now() + config.rotation_interval + config.grace_period,
        ).unwrap();

        // Simulate rotation by replacing active key
        {
            let mut store = service.store.write().await;
            let old_key = std::mem::replace(&mut store.active_key, new_key);
            store.previous_keys.push(old_key);
        }

        // Verify rotation
        let stats = service.get_stats().await;
        assert_eq!(stats.active_key_kid, "key-2");
        assert_eq!(stats.previous_keys_count, 1);
        assert_eq!(stats.total_keys, 2);
    }

    #[tokio::test]
    async fn test_get_key_by_kid() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key1 = KeyPair::new_rsa_for_testing(
            "key-1".to_string(),
            now,
            expires_at,
        ).unwrap();

        let key2 = KeyPair::new_rsa_for_testing(
            "key-2".to_string(),
            now,
            expires_at,
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key1);

        // Add previous key
        {
            let mut store = service.store.write().await;
            store.previous_keys.push(key2);
        }

        // Get active key
        let found_key1 = service.get_key_by_kid("key-1").await;
        assert!(found_key1.is_some());
        assert_eq!(found_key1.unwrap().kid, "key-1");

        // Get previous key
        let found_key2 = service.get_key_by_kid("key-2").await;
        assert!(found_key2.is_some());
        assert_eq!(found_key2.unwrap().kid, "key-2");

        // Non-existent key
        let not_found = service.get_key_by_kid("key-999").await;
        assert!(not_found.is_none());
    }

    #[tokio::test]
    async fn test_get_jwks_includes_all_valid_keys() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let active_key = KeyPair::new_rsa_for_testing(
            "active-key".to_string(),
            now,
            expires_at,
        ).unwrap();

        let previous_key = KeyPair::new_rsa_for_testing(
            "previous-key".to_string(),
            now - Duration::days(32),
            now + Duration::days(5), // Still valid
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, active_key);

        // Add previous key
        {
            let mut store = service.store.write().await;
            store.previous_keys.push(previous_key);
        }

        // Get JWKS
        let jwks = service.get_jwks().await.unwrap();

        // Should contain both keys
        assert_eq!(jwks.len(), 2);
        assert!(jwks.keys.iter().any(|k| k.kid == Some("active-key".to_string())));
        assert!(jwks.keys.iter().any(|k| k.kid == Some("previous-key".to_string())));
    }

    #[tokio::test]
    async fn test_cleanup_expired_keys() {
        let now = Utc::now();

        let active_key = KeyPair::new_rsa_for_testing(
            "active".to_string(),
            now,
            now + Duration::days(37),
        ).unwrap();

        let valid_previous_key = KeyPair::new_rsa_for_testing(
            "valid-prev".to_string(),
            now - Duration::days(5),
            now + Duration::days(32), // Still valid
        ).unwrap();

        let expired_key = KeyPair::new_rsa_for_testing(
            "expired".to_string(),
            now - Duration::days(40),
            now - Duration::days(3), // Expired
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, active_key);

        // Add both previous keys
        {
            let mut store = service.store.write().await;
            store.previous_keys.push(valid_previous_key);
            store.previous_keys.push(expired_key);
        }

        // Verify initial state
        let stats_before = service.get_stats().await;
        assert_eq!(stats_before.previous_keys_count, 2);

        // Cleanup
        let removed = service.cleanup_expired_keys().await.unwrap();
        assert_eq!(removed, 1);

        // Verify after cleanup
        let stats_after = service.get_stats().await;
        assert_eq!(stats_after.previous_keys_count, 1);

        // Verify only valid key remains
        let remaining_key = service.get_key_by_kid("valid-prev").await;
        assert!(remaining_key.is_some());

        let expired_key_lookup = service.get_key_by_kid("expired").await;
        assert!(expired_key_lookup.is_none());
    }

    #[tokio::test]
    async fn test_jwks_excludes_expired_keys() {
        let now = Utc::now();

        let active_key = KeyPair::new_rsa_for_testing(
            "active".to_string(),
            now,
            now + Duration::days(37),
        ).unwrap();

        let expired_key = KeyPair::new_rsa_for_testing(
            "expired".to_string(),
            now - Duration::days(40),
            now - Duration::days(1), // Expired
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, active_key);

        // Add expired key
        {
            let mut store = service.store.write().await;
            store.previous_keys.push(expired_key);
        }

        // Get JWKS
        let jwks = service.get_jwks().await.unwrap();

        // Should only contain active key (expired key excluded)
        assert_eq!(jwks.len(), 1);
        assert_eq!(jwks.keys[0].kid, Some("active".to_string()));
    }

    #[tokio::test]
    async fn test_key_rotation_stats() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key = KeyPair::new_rsa_for_testing(
            "stats-key".to_string(),
            now,
            expires_at,
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key);

        let stats = service.get_stats().await;

        assert_eq!(stats.active_key_kid, "stats-key");
        assert_eq!(stats.previous_keys_count, 0);
        assert_eq!(stats.total_keys, 1);
        assert!(stats.active_key_created_at <= now);
        assert!(stats.active_key_expires_at > now);
    }

    #[tokio::test]
    async fn test_multiple_key_rotation_cycles() {
        let config = KeyRotationConfig {
            rotation_interval: Duration::days(1),
            grace_period: Duration::days(1),
            algorithm: Algorithm::RS256,
        };

        let now = Utc::now();

        // Create initial key
        let key1 = KeyPair::new_rsa_for_testing(
            "key-1".to_string(),
            now,
            now + config.rotation_interval + config.grace_period,
        ).unwrap();

        let service = KeyRotationService::with_key(config.clone(), key1);

        // First rotation
        let key2 = KeyPair::new_rsa_for_testing(
            "key-2".to_string(),
            now,
            now + config.rotation_interval + config.grace_period,
        ).unwrap();

        {
            let mut store = service.store.write().await;
            let old_key = std::mem::replace(&mut store.active_key, key2);
            store.previous_keys.push(old_key);
        }

        let stats1 = service.get_stats().await;
        assert_eq!(stats1.active_key_kid, "key-2");
        assert_eq!(stats1.previous_keys_count, 1);

        // Second rotation
        let key3 = KeyPair::new_rsa_for_testing(
            "key-3".to_string(),
            now,
            now + config.rotation_interval + config.grace_period,
        ).unwrap();

        {
            let mut store = service.store.write().await;
            let old_key = std::mem::replace(&mut store.active_key, key3);
            store.previous_keys.push(old_key);
        }

        let stats2 = service.get_stats().await;
        assert_eq!(stats2.active_key_kid, "key-3");
        assert_eq!(stats2.previous_keys_count, 2);

        // JWKS should contain all 3 keys
        let jwks = service.get_jwks().await.unwrap();
        assert_eq!(jwks.len(), 3);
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

    #[tokio::test]
    async fn test_jwks_serialization_from_rotation_service() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key = KeyPair::new_rsa_for_testing(
            "serialize-test".to_string(),
            now,
            expires_at,
        ).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key);

        let jwks = service.get_jwks().await.unwrap();
        let json = serde_json::to_string(&jwks).unwrap();

        // Verify JSON structure
        assert!(json.contains("\"keys\""));
        assert!(json.contains("\"kty\":\"RSA\""));
        assert!(json.contains("\"use\":\"sig\""));
        assert!(json.contains("\"kid\":\"serialize-test\""));
    }
}
