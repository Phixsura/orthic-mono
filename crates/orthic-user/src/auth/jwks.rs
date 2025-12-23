//! JSON Web Key Set (JWKS) support for public key distribution.
//!
//! JWKS is a standard format (RFC 7517) for publishing public keys used to verify JWTs.
//! This allows clients to verify tokens without sharing the private signing key.
//!
//! # Usage
//!
//! ```ignore
//! // Serve at /.well-known/jwks.json
//! let jwks = jwks_service.get_jwks().await?;
//! let json = serde_json::to_string(&jwks)?;
//! ```
//!
//! # Key Rotation
//!
//! For production, implement key rotation:
//! - Keep both old and new public keys in JWKS during transition
//! - Clients cache JWKS and automatically fetch updates
//! - Tokens signed with old key remain valid during rotation period

use serde::{Deserialize, Serialize};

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
}
