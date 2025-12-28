//! JWKS-based ID Token signature verification.
//!
//! Fetches public keys from OAuth providers' JWKS endpoints and verifies
//! ID Token signatures. Keys are cached with automatic refresh.
//!
//! # Supported Providers
//!
//! - Google: `https://www.googleapis.com/oauth2/v3/certs`
//! - Apple: `https://appleid.apple.com/auth/keys`
//!
//! # Security
//!
//! This module ensures ID Tokens are:
//! 1. Signed by the claimed provider (signature verification)
//! 2. Not expired (exp claim)
//! 3. Intended for this application (aud claim)
//! 4. Issued by the expected provider (iss claim)

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::error::AuthError;
use crate::types::SocialProvider;

// ============================================================
// JWKS Types
// ============================================================

/// A JSON Web Key from a provider's JWKS endpoint.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ProviderJwk {
    /// Key type (RSA, EC, etc.)
    pub kty: String,

    /// Key ID
    #[serde(default)]
    pub kid: Option<String>,

    /// Algorithm
    #[serde(default)]
    pub alg: Option<String>,

    /// Public key use (sig = signature)
    #[serde(rename = "use", default)]
    pub use_: Option<String>,

    // RSA fields
    /// RSA modulus (base64url)
    #[serde(default)]
    pub n: Option<String>,

    /// RSA exponent (base64url)
    #[serde(default)]
    pub e: Option<String>,

    // EC fields
    /// EC curve name
    #[serde(default)]
    pub crv: Option<String>,

    /// EC x coordinate
    #[serde(default)]
    pub x: Option<String>,

    /// EC y coordinate
    #[serde(default)]
    pub y: Option<String>,
}

/// JWKS response from a provider.
#[derive(Debug, Clone, Deserialize)]
pub struct ProviderJwks {
    pub keys: Vec<ProviderJwk>,
}

/// Cached JWKS with expiration.
#[derive(Debug, Clone)]
struct CachedJwks {
    jwks: ProviderJwks,
    fetched_at: Instant,
}

impl CachedJwks {
    fn is_expired(&self, ttl: Duration) -> bool {
        self.fetched_at.elapsed() > ttl
    }
}

// ============================================================
// ID Token Claims
// ============================================================

/// Common claims in ID Tokens from various providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdTokenClaims {
    /// Subject (provider's user ID)
    pub sub: String,

    /// Issuer
    pub iss: String,

    /// Audience (client ID)
    pub aud: IdTokenAudience,

    /// Expiration time
    pub exp: i64,

    /// Issued at
    pub iat: i64,

    /// Nonce (for replay protection)
    #[serde(default)]
    pub nonce: Option<String>,

    /// Email
    #[serde(default)]
    pub email: Option<String>,

    /// Email verified
    #[serde(default)]
    pub email_verified: Option<bool>,

    /// Name
    #[serde(default)]
    pub name: Option<String>,

    /// Picture URL
    #[serde(default)]
    pub picture: Option<String>,

    // Apple-specific
    /// Apple: email verified as string
    #[serde(default)]
    pub is_private_email: Option<String>,

    /// Apple: real user status
    #[serde(default)]
    pub real_user_status: Option<i32>,
}

/// Audience can be a string or array of strings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum IdTokenAudience {
    Single(String),
    Multiple(Vec<String>),
}

impl IdTokenAudience {
    /// Check if the audience contains the expected client ID.
    pub fn contains(&self, client_id: &str) -> bool {
        match self {
            IdTokenAudience::Single(aud) => aud == client_id,
            IdTokenAudience::Multiple(auds) => auds.iter().any(|a| a == client_id),
        }
    }
}

// ============================================================
// JWKS Verifier
// ============================================================

/// Configuration for a provider's JWKS verification.
#[derive(Debug, Clone)]
pub struct ProviderJwksConfig {
    /// JWKS endpoint URL
    pub jwks_url: String,

    /// Expected issuer claim
    pub issuer: String,

    /// Client ID (for audience verification)
    pub client_id: String,

    /// Allowed algorithms
    pub algorithms: Vec<Algorithm>,
}

impl ProviderJwksConfig {
    /// Create config for Google.
    pub fn google(client_id: String) -> Self {
        Self {
            jwks_url: "https://www.googleapis.com/oauth2/v3/certs".to_string(),
            issuer: "https://accounts.google.com".to_string(),
            client_id,
            algorithms: vec![Algorithm::RS256],
        }
    }

    /// Create config for Apple.
    pub fn apple(client_id: String) -> Self {
        Self {
            jwks_url: "https://appleid.apple.com/auth/keys".to_string(),
            issuer: "https://appleid.apple.com".to_string(),
            client_id,
            algorithms: vec![Algorithm::RS256, Algorithm::ES256],
        }
    }
}

/// JWKS-based ID Token verifier.
///
/// Fetches public keys from provider JWKS endpoints and verifies ID Token signatures.
pub struct JwksVerifier {
    client: Client,
    cache: Arc<RwLock<HashMap<SocialProvider, CachedJwks>>>,
    configs: HashMap<SocialProvider, ProviderJwksConfig>,
    cache_ttl: Duration,
}

impl JwksVerifier {
    /// Create a new JWKS verifier.
    pub fn new() -> Self {
        Self {
            client: Client::new(),
            cache: Arc::new(RwLock::new(HashMap::new())),
            configs: HashMap::new(),
            cache_ttl: Duration::from_secs(3600), // 1 hour default
        }
    }

    /// Set cache TTL.
    pub fn with_cache_ttl(mut self, ttl: Duration) -> Self {
        self.cache_ttl = ttl;
        self
    }

    /// Register a provider configuration.
    pub fn register_provider(
        mut self,
        provider: SocialProvider,
        config: ProviderJwksConfig,
    ) -> Self {
        self.configs.insert(provider, config);
        self
    }

    /// Verify an ID token and return the claims.
    ///
    /// # Arguments
    /// * `provider` - The OAuth provider
    /// * `id_token` - The ID token to verify
    /// * `expected_nonce` - Expected nonce value (optional)
    ///
    /// # Returns
    /// Verified ID token claims.
    pub async fn verify_id_token(
        &self,
        provider: SocialProvider,
        id_token: &str,
        expected_nonce: Option<&str>,
    ) -> Result<IdTokenClaims, AuthError> {
        // Get provider config
        let config = self.configs.get(&provider).ok_or_else(|| {
            AuthError::SocialLoginFailed(format!("JWKS not configured for {:?}", provider))
        })?;

        // Decode header to get kid
        let header = decode_header(id_token)
            .map_err(|e| AuthError::SocialLoginFailed(format!("Invalid ID token header: {}", e)))?;

        let kid = header.kid.as_ref().ok_or_else(|| {
            AuthError::SocialLoginFailed("ID token missing kid in header".to_string())
        })?;

        // Get JWKS (from cache or fetch)
        let jwks = self.get_jwks(provider, &config.jwks_url).await?;

        // Find the matching key
        let jwk = jwks
            .keys
            .iter()
            .find(|k| k.kid.as_ref() == Some(kid))
            .ok_or_else(|| {
                AuthError::SocialLoginFailed(format!("No matching key found for kid: {}", kid))
            })?;

        // Build decoding key
        let decoding_key = self.build_decoding_key(jwk)?;

        // Build validation
        let mut validation = Validation::new(header.alg);
        validation.set_issuer(&[&config.issuer]);
        validation.set_audience(&[&config.client_id]);

        // Decode and verify
        let token_data =
            decode::<IdTokenClaims>(id_token, &decoding_key, &validation).map_err(|e| {
                AuthError::SocialLoginFailed(format!("ID token verification failed: {}", e))
            })?;

        let claims = token_data.claims;

        // Verify nonce if provided (use constant-time comparison)
        if let Some(expected) = expected_nonce {
            use subtle::ConstantTimeEq;
            match &claims.nonce {
                Some(nonce) if nonce.as_bytes().ct_eq(expected.as_bytes()).into() => {}
                Some(_) => {
                    return Err(AuthError::SocialLoginFailed(
                        "ID token nonce mismatch".to_string(),
                    ));
                }
                None => {
                    return Err(AuthError::SocialLoginFailed(
                        "ID token missing nonce claim".to_string(),
                    ));
                }
            }
        }

        // Verify audience
        if !claims.aud.contains(&config.client_id) {
            return Err(AuthError::SocialLoginFailed(
                "ID token audience mismatch".to_string(),
            ));
        }

        Ok(claims)
    }

    /// Get JWKS for a provider (from cache or fetch).
    async fn get_jwks(
        &self,
        provider: SocialProvider,
        jwks_url: &str,
    ) -> Result<ProviderJwks, AuthError> {
        // Check cache
        {
            let cache = self.cache.read().await;
            if let Some(cached) = cache.get(&provider) {
                if !cached.is_expired(self.cache_ttl) {
                    return Ok(cached.jwks.clone());
                }
            }
        }

        // Fetch fresh JWKS
        let jwks = self.fetch_jwks(jwks_url).await?;

        // Update cache
        {
            let mut cache = self.cache.write().await;
            cache.insert(
                provider,
                CachedJwks {
                    jwks: jwks.clone(),
                    fetched_at: Instant::now(),
                },
            );
        }

        Ok(jwks)
    }

    /// Fetch JWKS from a URL with timeout protection.
    async fn fetch_jwks(&self, url: &str) -> Result<ProviderJwks, AuthError> {
        let fetch_future = async {
            let response = self.client.get(url).send().await.map_err(|e| {
                AuthError::SocialLoginFailed(format!("Failed to fetch JWKS: {}", e))
            })?;

            if !response.status().is_success() {
                return Err(AuthError::SocialLoginFailed(format!(
                    "JWKS fetch failed with status: {}",
                    response.status()
                )));
            }

            let jwks: ProviderJwks = response.json().await.map_err(|e| {
                AuthError::SocialLoginFailed(format!("Failed to parse JWKS: {}", e))
            })?;

            Ok(jwks)
        };

        tokio::time::timeout(std::time::Duration::from_secs(30), fetch_future)
            .await
            .map_err(|_| AuthError::SocialLoginFailed("JWKS fetch timed out".to_string()))?
    }

    /// Build a decoding key from a JWK.
    fn build_decoding_key(&self, jwk: &ProviderJwk) -> Result<DecodingKey, AuthError> {
        match jwk.kty.as_str() {
            "RSA" => {
                let n = jwk
                    .n
                    .as_ref()
                    .ok_or_else(|| AuthError::SocialLoginFailed("RSA key missing n".to_string()))?;
                let e = jwk
                    .e
                    .as_ref()
                    .ok_or_else(|| AuthError::SocialLoginFailed("RSA key missing e".to_string()))?;

                DecodingKey::from_rsa_components(n, e)
                    .map_err(|e| AuthError::SocialLoginFailed(format!("Invalid RSA key: {}", e)))
            }
            "EC" => {
                let x = jwk
                    .x
                    .as_ref()
                    .ok_or_else(|| AuthError::SocialLoginFailed("EC key missing x".to_string()))?;
                let y = jwk
                    .y
                    .as_ref()
                    .ok_or_else(|| AuthError::SocialLoginFailed("EC key missing y".to_string()))?;

                DecodingKey::from_ec_components(x, y)
                    .map_err(|e| AuthError::SocialLoginFailed(format!("Invalid EC key: {}", e)))
            }
            other => Err(AuthError::SocialLoginFailed(format!(
                "Unsupported key type: {}",
                other
            ))),
        }
    }

    /// Clear the JWKS cache for a provider.
    pub async fn clear_cache(&self, provider: SocialProvider) {
        let mut cache = self.cache.write().await;
        cache.remove(&provider);
    }

    /// Clear all cached JWKS.
    pub async fn clear_all_cache(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
    }
}

impl Default for JwksVerifier {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_jwks_config_google() {
        let config = ProviderJwksConfig::google("test-client-id".to_string());
        assert_eq!(config.issuer, "https://accounts.google.com");
        assert!(config.jwks_url.contains("googleapis.com"));
    }

    #[test]
    fn test_provider_jwks_config_apple() {
        let config = ProviderJwksConfig::apple("com.example.app".to_string());
        assert_eq!(config.issuer, "https://appleid.apple.com");
        assert!(config.jwks_url.contains("appleid.apple.com"));
    }

    #[test]
    fn test_id_token_audience_single() {
        let aud = IdTokenAudience::Single("client123".to_string());
        assert!(aud.contains("client123"));
        assert!(!aud.contains("other"));
    }

    #[test]
    fn test_id_token_audience_multiple() {
        let aud = IdTokenAudience::Multiple(vec!["client1".to_string(), "client2".to_string()]);
        assert!(aud.contains("client1"));
        assert!(aud.contains("client2"));
        assert!(!aud.contains("client3"));
    }

    #[test]
    fn test_jwks_verifier_creation() {
        let verifier = JwksVerifier::new()
            .with_cache_ttl(Duration::from_secs(1800))
            .register_provider(
                SocialProvider::Google,
                ProviderJwksConfig::google("test".to_string()),
            );

        assert!(verifier.configs.contains_key(&SocialProvider::Google));
    }

    #[test]
    fn test_cached_jwks_expiration() {
        let cached = CachedJwks {
            jwks: ProviderJwks { keys: vec![] },
            fetched_at: Instant::now() - Duration::from_secs(7200), // 2 hours ago
        };

        // Should be expired with 1 hour TTL
        assert!(cached.is_expired(Duration::from_secs(3600)));

        // Should not be expired with 3 hour TTL
        assert!(!cached.is_expired(Duration::from_secs(10800)));
    }
}
