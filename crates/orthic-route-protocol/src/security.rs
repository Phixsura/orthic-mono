//! Security configuration types.
//!
//! This module defines types for request signature verification,
//! providing tamper protection and replay attack prevention.

use serde::{Deserialize, Serialize};

/// Security configuration for request protection.
///
/// Provides HMAC-SHA256 based request signing for tamper protection
/// and replay attack prevention via nonce tracking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    /// Request signature verification configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<SignatureConfig>,

    /// IP allowlist configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_allowlist: Option<IpAllowlistConfig>,
}

/// Request signature verification configuration.
///
/// ## Headers Required
///
/// When enabled, clients must provide:
/// - `X-Signature-Timestamp`: Unix timestamp (seconds)
/// - `X-Signature-Nonce`: Unique request ID (prevents replay)
/// - `X-Signature`: Base64-encoded HMAC-SHA256 signature
///
/// ## Signature Calculation
///
/// ```text
/// message = METHOD + "\n" + PATH + "\n" + TIMESTAMP + "\n" + NONCE + "\n" + SHA256(BODY)
/// signature = Base64(HMAC-SHA256(API_KEY, message))
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureConfig {
    /// Whether signature verification is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Timestamp tolerance in seconds.
    /// Requests with timestamps outside this window are rejected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_tolerance_secs: Option<u32>,

    /// Nonce cache TTL in seconds.
    /// How long to remember used nonces to prevent replay attacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce_ttl_secs: Option<u32>,

    /// Hash algorithm to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub algorithm: Option<SignatureAlgorithm>,

    /// Action when signature verification fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_failure: Option<SignatureFailureAction>,
}

/// Signature algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SignatureAlgorithm {
    /// HMAC-SHA256 (default, recommended).
    #[default]
    HmacSha256,
    /// HMAC-SHA512 (more secure, slightly slower).
    HmacSha512,
}

/// Action when signature verification fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SignatureFailureAction {
    /// Block the request with 401 Unauthorized (default).
    #[default]
    Block,
    /// Log the failure but allow the request to proceed.
    LogOnly,
}

/// IP allowlist configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAllowlistConfig {
    /// Whether IP allowlist is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// List of allowed IP addresses or CIDR ranges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addresses: Option<Vec<String>>,

    /// Action when IP is not in allowlist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_failure: Option<IpAllowlistAction>,
}

/// Action when IP is not in allowlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IpAllowlistAction {
    /// Block the request with 403 Forbidden (default).
    #[default]
    Block,
    /// Log the violation but allow the request.
    LogOnly,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signature_config_parse() {
        let yaml = r#"
signature:
  enabled: true
  timestamp_tolerance_secs: 300
  nonce_ttl_secs: 600
  algorithm: hmac_sha256
  on_failure: block
"#;
        let config: SecurityConfig = serde_yaml::from_str(yaml).unwrap();
        let sig = config.signature.unwrap();
        assert_eq!(sig.enabled, Some(true));
        assert_eq!(sig.timestamp_tolerance_secs, Some(300));
        assert_eq!(sig.nonce_ttl_secs, Some(600));
        assert_eq!(sig.algorithm, Some(SignatureAlgorithm::HmacSha256));
        assert_eq!(sig.on_failure, Some(SignatureFailureAction::Block));
    }

    #[test]
    fn test_ip_allowlist_parse() {
        let yaml = r#"
ip_allowlist:
  enabled: true
  addresses:
    - "192.168.1.0/24"
    - "10.0.0.1"
  on_failure: block
"#;
        let config: SecurityConfig = serde_yaml::from_str(yaml).unwrap();
        let ip = config.ip_allowlist.unwrap();
        assert_eq!(ip.enabled, Some(true));
        assert_eq!(ip.addresses.unwrap().len(), 2);
        assert_eq!(ip.on_failure, Some(IpAllowlistAction::Block));
    }

    #[test]
    fn test_algorithm_serde() {
        let algo = SignatureAlgorithm::HmacSha512;
        let json = serde_json::to_string(&algo).unwrap();
        assert_eq!(json, "\"hmac_sha512\"");
        let parsed: SignatureAlgorithm = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, algo);
    }

    #[test]
    fn test_minimal_config() {
        let yaml = r#"
signature:
  enabled: true
"#;
        let config: SecurityConfig = serde_yaml::from_str(yaml).unwrap();
        let sig = config.signature.unwrap();
        assert_eq!(sig.enabled, Some(true));
        assert!(sig.timestamp_tolerance_secs.is_none());
    }
}
