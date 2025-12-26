//! Signature verifier implementation.

use super::{NonceCache, SignatureError};
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, Mac};
use crate::config::SignatureConfig;
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// Request signature data for verification.
pub struct SignatureData<'a> {
    pub api_key: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub timestamp: &'a str,
    pub nonce: &'a str,
    pub body_hash: &'a [u8],
    pub signature: &'a str,
}

/// HMAC-SHA256 signature verifier.
#[derive(Clone)]
pub struct SignatureVerifier {
    config: SignatureConfig,
    nonce_cache: NonceCache,
}

impl SignatureVerifier {
    /// Create a new signature verifier.
    pub fn new(config: SignatureConfig, nonce_cache: NonceCache) -> Self {
        Self {
            config,
            nonce_cache,
        }
    }

    /// Check if signature verification is enabled.
    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    /// Verify a request signature.
    pub async fn verify(&self, data: SignatureData<'_>) -> Result<(), SignatureError> {
        // 1. Parse and validate timestamp
        let ts: i64 = data
            .timestamp
            .parse()
            .map_err(|_| SignatureError::InvalidTimestamp)?;

        let now = chrono::Utc::now().timestamp();
        let tolerance = self.config.timestamp_tolerance_secs as i64;

        if (now - ts).abs() > tolerance {
            return Err(SignatureError::TimestampExpired);
        }

        // 2. Check nonce (replay prevention)
        if !self.nonce_cache.try_insert(data.nonce).await? {
            return Err(SignatureError::NonceReused);
        }

        // 3. Calculate expected signature
        let message = format!(
            "{}\n{}\n{}\n{}\n{}",
            data.method,
            data.path,
            data.timestamp,
            data.nonce,
            hex::encode(data.body_hash)
        );

        let mut mac = HmacSha256::new_from_slice(data.api_key.as_bytes())
            .expect("HMAC accepts any key size");
        mac.update(message.as_bytes());
        let expected = STANDARD.encode(mac.finalize().into_bytes());

        // 4. Constant-time comparison
        let sig_bytes = data.signature.as_bytes();
        let expected_bytes = expected.as_bytes();

        if sig_bytes.len() != expected_bytes.len() {
            return Err(SignatureError::InvalidSignature);
        }

        if sig_bytes.ct_eq(expected_bytes).into() {
            Ok(())
        } else {
            Err(SignatureError::InvalidSignature)
        }
    }

    /// Hash request body using SHA256.
    pub fn hash_body(body: &[u8]) -> Vec<u8> {
        use sha2::Digest;
        let mut hasher = Sha256::new();
        hasher.update(body);
        hasher.finalize().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_body() {
        let body = b"hello world";
        let hash = SignatureVerifier::hash_body(body);
        assert_eq!(hash.len(), 32); // SHA256 = 32 bytes
    }
}
