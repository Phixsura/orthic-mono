//! Apple Sign In provider.
//!
//! Apple uses OIDC but with some unique characteristics:
//! - Returns user info only on first authorization
//! - Uses JWT for client authentication (not client_secret)
//! - Supports "Hide My Email" for privacy
//!
//! # Endpoints
//!
//! - Authorization: `https://appleid.apple.com/auth/authorize`
//! - Token: `https://appleid.apple.com/auth/token`
//! - Keys: `https://appleid.apple.com/auth/keys`
//!
//! # Response Modes
//!
//! Apple supports `form_post` response mode which POSTs data to callback.

use std::sync::Arc;

use async_trait::async_trait;
use orthic_telemetry::warn_;
use reqwest::Client;
use serde::Deserialize;

use super::jwks_verifier::JwksVerifier;
use super::{OAuthTokens, SocialLoginProvider, SocialProfile};
use crate::error::AuthError;
use crate::types::SocialProvider;

const AUTHORIZATION_URL: &str = "https://appleid.apple.com/auth/authorize";
const TOKEN_URL: &str = "https://appleid.apple.com/auth/token";

/// Apple Sign In provider configuration.
#[derive(Debug, Clone)]
pub struct AppleConfig {
    /// Client ID (Service ID from Apple Developer Console)
    pub client_id: String,

    /// Team ID from Apple Developer Console
    pub team_id: String,

    /// Key ID for the private key
    pub key_id: String,

    /// Private key in PEM format (for generating client_secret JWT)
    pub private_key_pem: String,

    /// Redirect URI
    pub redirect_uri: String,
}

/// Apple Sign In provider.
pub struct AppleProvider {
    config: AppleConfig,
    client: Client,
    /// Optional JWKS verifier for signature verification.
    jwks_verifier: Option<Arc<JwksVerifier>>,
}

impl AppleProvider {
    /// Create a new Apple Sign In provider.
    pub fn new(config: AppleConfig) -> Self {
        Self {
            config,
            client: Client::new(),
            jwks_verifier: None,
        }
    }

    /// Enable JWKS signature verification.
    pub fn with_jwks_verifier(mut self, verifier: Arc<JwksVerifier>) -> Self {
        self.jwks_verifier = Some(verifier);
        self
    }

    /// Generate client_secret JWT for Apple.
    ///
    /// Apple requires a JWT signed with your private key instead of a static secret.
    fn generate_client_secret(&self) -> Result<String, AuthError> {
        use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
        use serde::Serialize;

        #[derive(Serialize)]
        struct Claims {
            iss: String,
            iat: i64,
            exp: i64,
            aud: String,
            sub: String,
        }

        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            iss: self.config.team_id.clone(),
            iat: now,
            exp: now + 86400 * 180, // 180 days max
            aud: "https://appleid.apple.com".to_string(),
            sub: self.config.client_id.clone(),
        };

        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(self.config.key_id.clone());

        let key =
            EncodingKey::from_ec_pem(self.config.private_key_pem.as_bytes()).map_err(|e| {
                AuthError::SocialLoginFailed(format!("Invalid Apple private key: {}", e))
            })?;

        encode(&header, &claims, &key).map_err(|e| {
            AuthError::SocialLoginFailed(format!("Failed to generate Apple client_secret: {}", e))
        })
    }
}

#[derive(Debug, Deserialize)]
struct AppleTokenResponse {
    access_token: String,
    token_type: String,
    expires_in: Option<u64>,
    refresh_token: Option<String>,
    id_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[async_trait]
impl SocialLoginProvider for AppleProvider {
    fn provider(&self) -> SocialProvider {
        SocialProvider::Apple
    }

    fn authorization_url(&self, state: &str, nonce: Option<&str>) -> String {
        let mut url = format!(
            "{}?client_id={}&redirect_uri={}&response_type=code%20id_token&response_mode=form_post&scope=name%20email&state={}",
            AUTHORIZATION_URL,
            urlencoding::encode(&self.config.client_id),
            urlencoding::encode(&self.config.redirect_uri),
            urlencoding::encode(state),
        );

        if let Some(nonce) = nonce {
            url.push_str(&format!("&nonce={}", urlencoding::encode(nonce)));
        }

        url
    }

    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError> {
        let client_secret = self.generate_client_secret()?;

        let params = [
            ("code", code),
            ("client_id", &self.config.client_id),
            ("client_secret", &client_secret),
            ("redirect_uri", &self.config.redirect_uri),
            ("grant_type", "authorization_code"),
        ];

        let response = self
            .client
            .post(TOKEN_URL)
            .form(&params)
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Token request failed: {}", e)))?;

        if !response.status().is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AuthError::SocialLoginFailed(format!(
                "Token exchange failed: {}",
                error_body
            )));
        }

        let token_response: AppleTokenResponse = response
            .json()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Failed to parse token: {}", e)))?;

        if let Some(error) = token_response.error {
            let description = token_response.error_description.unwrap_or_default();
            return Err(AuthError::SocialLoginFailed(format!(
                "Apple error: {} - {}",
                error, description
            )));
        }

        Ok(OAuthTokens {
            access_token: token_response.access_token,
            refresh_token: token_response.refresh_token,
            expires_in: token_response.expires_in,
            token_type: token_response.token_type,
            id_token: token_response.id_token,
            scopes: vec!["name".to_string(), "email".to_string()],
        })
    }

    async fn get_profile(&self, tokens: &OAuthTokens) -> Result<SocialProfile, AuthError> {
        // Apple doesn't have a userinfo endpoint - all info is in the ID token
        // Note: Nonce verification is skipped here as this fallback path
        // is only used when the handler couldn't decode the token itself.
        let id_token = tokens.id_token.as_ref().ok_or_else(|| {
            AuthError::SocialLoginFailed("Apple did not return ID token".to_string())
        })?;

        self.decode_id_token(id_token, None).await?.ok_or_else(|| {
            AuthError::SocialLoginFailed("Failed to decode Apple ID token".to_string())
        })
    }

    async fn decode_id_token(
        &self,
        id_token: &str,
        expected_nonce: Option<&str>,
    ) -> Result<Option<SocialProfile>, AuthError> {
        // If JWKS verifier is configured, use it for secure verification
        if let Some(ref verifier) = self.jwks_verifier {
            let claims = verifier
                .verify_id_token(SocialProvider::Apple, id_token, expected_nonce)
                .await?;

            // Apple may return email_verified as bool or not at all
            let email_verified = claims.email_verified.unwrap_or(false);

            return Ok(Some(SocialProfile {
                provider: SocialProvider::Apple,
                provider_user_id: claims.sub,
                email: claims.email,
                email_verified,
                display_name: claims.name,
                avatar_url: None,
                wechat_union_id: None,
                raw_profile: serde_json::json!({
                    "is_private_email": claims.is_private_email,
                    "real_user_status": claims.real_user_status,
                }),
            }));
        }

        // Fallback: decode-only mode (insecure, for development only)
        warn_!(
            "Apple ID token decoded without signature verification - \
             configure JwksVerifier for production use"
        );

        let parts: Vec<&str> = id_token.split('.').collect();
        if parts.len() != 3 {
            return Err(AuthError::SocialLoginFailed(
                "Invalid ID token format".to_string(),
            ));
        }

        let payload = parts[1];
        let decoded =
            base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, payload)
                .map_err(|e| {
                    AuthError::SocialLoginFailed(format!("Failed to decode ID token: {}", e))
                })?;

        #[derive(Deserialize)]
        struct AppleIdTokenClaims {
            sub: String,
            email: Option<String>,
            email_verified: Option<String>, // Apple returns "true"/"false" as string
            is_private_email: Option<String>,
            real_user_status: Option<i32>,
            nonce: Option<String>,
        }

        let claims: AppleIdTokenClaims = serde_json::from_slice(&decoded).map_err(|e| {
            AuthError::SocialLoginFailed(format!("Failed to parse ID token: {}", e))
        })?;

        // Verify nonce to prevent replay attacks (use constant-time comparison)
        if let Some(expected) = expected_nonce {
            use subtle::ConstantTimeEq;
            match &claims.nonce {
                Some(token_nonce) if token_nonce.as_bytes().ct_eq(expected.as_bytes()).into() => {
                    // Nonce matches - OK
                }
                Some(_) => {
                    return Err(AuthError::SocialLoginFailed(
                        "ID token nonce mismatch - possible replay attack".to_string(),
                    ));
                }
                None => {
                    return Err(AuthError::SocialLoginFailed(
                        "ID token missing nonce claim".to_string(),
                    ));
                }
            }
        }

        let email_verified = claims.email_verified.map(|v| v == "true").unwrap_or(false);

        Ok(Some(SocialProfile {
            provider: SocialProvider::Apple,
            provider_user_id: claims.sub,
            email: claims.email,
            email_verified,
            display_name: None, // Apple only provides name on first auth, via form_post
            avatar_url: None,   // Apple doesn't provide avatar
            wechat_union_id: None,
            raw_profile: serde_json::json!({
                "is_private_email": claims.is_private_email,
                "real_user_status": claims.real_user_status,
            }),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_config() -> AppleConfig {
        AppleConfig {
            client_id: "com.example.app".to_string(),
            team_id: "TEAM123456".to_string(),
            key_id: "KEY123456".to_string(),
            private_key_pem: "-----BEGIN EC PRIVATE KEY-----\ntest\n-----END EC PRIVATE KEY-----"
                .to_string(),
            redirect_uri: "http://localhost:3000/callback".to_string(),
        }
    }

    #[test]
    fn test_apple_provider_creation() {
        let config = create_test_config();
        let provider = AppleProvider::new(config);

        assert_eq!(provider.provider(), SocialProvider::Apple);
    }

    #[test]
    fn test_authorization_url() {
        let config = create_test_config();
        let provider = AppleProvider::new(config);

        let url = provider.authorization_url("state123", Some("nonce456"));

        assert!(url.starts_with(AUTHORIZATION_URL));
        assert!(url.contains("client_id=com.example.app"));
        assert!(url.contains("state=state123"));
        assert!(url.contains("nonce=nonce456"));
        assert!(url.contains("response_mode=form_post"));
        assert!(url.contains("scope=name%20email"));
    }
}
