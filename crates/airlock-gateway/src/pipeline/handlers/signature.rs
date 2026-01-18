//! Request signature verification handler.
//!
//! Provides HMAC-based request signing for tamper protection and replay attack prevention.
//!
//! ## Headers Required
//!
//! When enabled, clients must provide:
//! - `X-Signature-Timestamp`: Unix timestamp (seconds)
//! - `X-Signature-Nonce`: Unique request ID (prevents replay)
//! - `X-Signature`: Base64-encoded HMAC-SHA256 signature
//!
//! ## Signature Calculation
//!
//! ```text
//! message = METHOD + "\n" + PATH + "\n" + TIMESTAMP + "\n" + NONCE + "\n" + SHA256(BODY)
//! signature = Base64(HMAC-SHA256(API_KEY, message))
//! ```

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, Mac};
use orthic_route_protocol::{SignatureAlgorithm, SignatureFailureAction};
use orthic_telemetry::{debug_, warn_};
use sha2::{Digest, Sha256, Sha512};
use std::collections::HashSet;
use std::sync::Arc;
use subtle::ConstantTimeEq;
use tokio::sync::RwLock;

type HmacSha256 = Hmac<Sha256>;
type HmacSha512 = Hmac<Sha512>;

/// Default timestamp tolerance in seconds.
const DEFAULT_TIMESTAMP_TOLERANCE_SECS: u32 = 300; // 5 minutes

/// In-memory nonce cache for replay prevention.
///
/// In production, this should be replaced with Redis-based storage
/// for distributed deployments.
#[derive(Clone)]
pub struct NonceCache {
    nonces: Arc<RwLock<HashSet<String>>>,
}

impl NonceCache {
    pub fn new() -> Self {
        Self {
            nonces: Arc::new(RwLock::new(HashSet::new())),
        }
    }

    /// Try to insert a nonce. Returns true if the nonce was new.
    pub async fn try_insert(&self, nonce: &str) -> bool {
        let mut guard = self.nonces.write().await;
        guard.insert(nonce.to_string())
    }

    /// Clear all nonces (for testing or scheduled cleanup).
    #[allow(dead_code)]
    pub async fn clear(&self) {
        let mut guard = self.nonces.write().await;
        guard.clear();
    }
}

impl Default for NonceCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Handler for request signature verification.
pub struct SignatureHandler {
    nonce_cache: NonceCache,
}

impl SignatureHandler {
    pub fn new() -> Self {
        Self {
            nonce_cache: NonceCache::new(),
        }
    }

    pub fn with_nonce_cache(nonce_cache: NonceCache) -> Self {
        Self { nonce_cache }
    }

    /// Verify request signature.
    #[allow(clippy::too_many_arguments)]
    fn verify_signature(
        &self,
        api_key: &str,
        method: &str,
        path: &str,
        timestamp: &str,
        nonce: &str,
        body_hash: &[u8],
        signature: &str,
        algorithm: SignatureAlgorithm,
    ) -> Result<(), String> {
        // Build message
        let message = format!(
            "{}\n{}\n{}\n{}\n{}",
            method,
            path,
            timestamp,
            nonce,
            hex::encode(body_hash)
        );

        // Calculate expected signature based on algorithm
        let expected = match algorithm {
            SignatureAlgorithm::HmacSha256 => {
                let mut mac = HmacSha256::new_from_slice(api_key.as_bytes())
                    .expect("HMAC accepts any key size");
                mac.update(message.as_bytes());
                STANDARD.encode(mac.finalize().into_bytes())
            }
            SignatureAlgorithm::HmacSha512 => {
                let mut mac = HmacSha512::new_from_slice(api_key.as_bytes())
                    .expect("HMAC accepts any key size");
                mac.update(message.as_bytes());
                STANDARD.encode(mac.finalize().into_bytes())
            }
        };

        // Constant-time comparison
        let sig_bytes = signature.as_bytes();
        let expected_bytes = expected.as_bytes();

        if sig_bytes.len() != expected_bytes.len() {
            return Err("signature length mismatch".to_string());
        }

        if sig_bytes.ct_eq(expected_bytes).into() {
            Ok(())
        } else {
            Err("signature verification failed".to_string())
        }
    }

    /// Hash request body using SHA256.
    pub fn hash_body(body: &[u8]) -> Vec<u8> {
        let mut hasher = Sha256::new();
        hasher.update(body);
        hasher.finalize().to_vec()
    }
}

impl Default for SignatureHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for SignatureHandler {
    fn name(&self) -> &'static str {
        "signature"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get security config from parsed route config
        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let security = match &auth.parsed_config.security {
            Some(s) => s,
            None => {
                debug_!(logid = %ctx.logid, "no security config, skipping signature check");
                return Ok(());
            }
        };

        let sig_config = match &security.signature {
            Some(s) if s.enabled == Some(true) => s,
            _ => {
                debug_!(logid = %ctx.logid, "signature verification disabled");
                return Ok(());
            }
        };

        // Get required headers from context
        let timestamp = ctx
            .get::<String>("sig_timestamp")
            .ok_or_else(|| OrthicError::unauthorized("missing X-Signature-Timestamp header"))?;

        let nonce = ctx
            .get::<String>("sig_nonce")
            .ok_or_else(|| OrthicError::unauthorized("missing X-Signature-Nonce header"))?;

        let signature = ctx
            .get::<String>("sig_signature")
            .ok_or_else(|| OrthicError::unauthorized("missing X-Signature header"))?;

        let method = ctx
            .get::<String>("sig_method")
            .unwrap_or_else(|| "POST".to_string());

        let path = ctx
            .get::<String>("sig_path")
            .unwrap_or_else(|| "/v1/chat/completions".to_string());

        let body_hash = ctx
            .get::<Vec<u8>>("sig_body_hash")
            .ok_or_else(|| OrthicError::internal("body hash not computed"))?;

        let api_key = &auth.api_key.id; // Use API key ID for HMAC

        // Get config values with defaults
        let tolerance = sig_config
            .timestamp_tolerance_secs
            .unwrap_or(DEFAULT_TIMESTAMP_TOLERANCE_SECS) as i64;
        let algorithm = sig_config.algorithm.unwrap_or_default();
        let on_failure = sig_config.on_failure.unwrap_or_default();

        // 1. Validate timestamp
        let ts: i64 = timestamp.parse().map_err(|_| {
            warn_!(logid = %ctx.logid, timestamp = %timestamp, "invalid timestamp format");
            OrthicError::unauthorized("invalid timestamp format")
        })?;

        let now = chrono::Utc::now().timestamp();
        if (now - ts).abs() > tolerance {
            warn_!(
                logid = %ctx.logid,
                timestamp = ts,
                now = now,
                tolerance = tolerance,
                "timestamp expired or out of tolerance"
            );
            return match on_failure {
                SignatureFailureAction::Block => {
                    Err(OrthicError::unauthorized("timestamp expired"))
                }
                SignatureFailureAction::LogOnly => Ok(()),
            };
        }

        // 2. Check nonce (replay prevention)
        if !self.nonce_cache.try_insert(&nonce).await {
            warn_!(logid = %ctx.logid, nonce = %nonce, "nonce reused - possible replay attack");
            return match on_failure {
                SignatureFailureAction::Block => Err(OrthicError::unauthorized("nonce reused")),
                SignatureFailureAction::LogOnly => Ok(()),
            };
        }

        // 3. Verify signature
        if let Err(e) = self.verify_signature(
            api_key,
            &method,
            &path,
            &timestamp,
            &nonce,
            &body_hash,
            &signature,
            algorithm,
        ) {
            warn_!(
                logid = %ctx.logid,
                method = %method,
                path = %path,
                error = %e,
                "signature verification failed"
            );
            return match on_failure {
                SignatureFailureAction::Block => Err(OrthicError::unauthorized(e)),
                SignatureFailureAction::LogOnly => Ok(()),
            };
        }

        debug_!(
            logid = %ctx.logid,
            method = %method,
            path = %path,
            "signature verified"
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_body() {
        let body = b"hello world";
        let hash = SignatureHandler::hash_body(body);
        assert_eq!(hash.len(), 32); // SHA256 = 32 bytes
    }

    #[tokio::test]
    async fn test_nonce_cache() {
        let cache = NonceCache::new();

        // First insert should succeed
        assert!(cache.try_insert("nonce1").await);

        // Second insert with same nonce should fail
        assert!(!cache.try_insert("nonce1").await);

        // Different nonce should succeed
        assert!(cache.try_insert("nonce2").await);
    }

    #[test]
    fn test_signature_verification() {
        let handler = SignatureHandler::new();
        let api_key = "test_api_key";
        let method = "POST";
        let path = "/v1/chat/completions";
        let timestamp = "1234567890";
        let nonce = "unique_nonce";
        let body = b"test body";
        let body_hash = SignatureHandler::hash_body(body);

        // Calculate expected signature
        let message = format!(
            "{}\n{}\n{}\n{}\n{}",
            method,
            path,
            timestamp,
            nonce,
            hex::encode(&body_hash)
        );
        let mut mac =
            HmacSha256::new_from_slice(api_key.as_bytes()).expect("HMAC accepts any key size");
        mac.update(message.as_bytes());
        let signature = STANDARD.encode(mac.finalize().into_bytes());

        // Should verify successfully
        let result = handler.verify_signature(
            api_key,
            method,
            path,
            timestamp,
            nonce,
            &body_hash,
            &signature,
            SignatureAlgorithm::HmacSha256,
        );
        assert!(result.is_ok());

        // Wrong signature should fail
        let result = handler.verify_signature(
            api_key,
            method,
            path,
            timestamp,
            nonce,
            &body_hash,
            "wrong_signature",
            SignatureAlgorithm::HmacSha256,
        );
        assert!(result.is_err());
    }
}
