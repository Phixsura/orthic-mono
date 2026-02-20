//! Google OAuth 2.0 / OpenID Connect provider.
//!
//! Google uses OIDC, so we can extract user info from the ID token
//! without making an additional API call.
//!
//! # Endpoints
//!
//! - Authorization: `https://accounts.google.com/o/oauth2/v2/auth`
//! - Token: `https://oauth2.googleapis.com/token`
//! - UserInfo: `https://www.googleapis.com/oauth2/v3/userinfo`
//!
//! # Scopes
//!
//! - `openid` - Required for OIDC
//! - `email` - User's email address
//! - `profile` - User's name and avatar

use std::sync::Arc;

use async_trait::async_trait;
use orthic_telemetry::warn_;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::jwks_verifier::JwksVerifier;
use super::{OAuthConfig, OAuthTokens, SocialLoginProvider, SocialProfile};
use crate::error::AuthError;
use crate::types::SocialProvider;

const AUTHORIZATION_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v3/userinfo";

/// Google OAuth provider.
pub struct GoogleProvider {
    config: OAuthConfig,
    client: Client,
    /// Optional JWKS verifier for signature verification.
    /// If None, falls back to insecure decode-only mode.
    jwks_verifier: Option<Arc<JwksVerifier>>,
}

impl GoogleProvider {
    /// Create a new Google OAuth provider.
    pub fn new(config: OAuthConfig) -> Self {
        Self {
            config,
            client: Client::new(),
            jwks_verifier: None,
        }
    }

    /// Create with default scopes for login.
    pub fn with_credentials(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
    ) -> Self {
        Self::new(OAuthConfig {
            client_id,
            client_secret,
            redirect_uri,
            scopes: vec![
                "openid".to_string(),
                "email".to_string(),
                "profile".to_string(),
            ],
        })
    }

    /// Enable JWKS signature verification.
    ///
    /// This is recommended for production use. Without this, ID tokens
    /// are only decoded but not verified, which is insecure.
    pub fn with_jwks_verifier(mut self, verifier: Arc<JwksVerifier>) -> Self {
        self.jwks_verifier = Some(verifier);
        self
    }
}

#[derive(Debug, Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
    token_type: String,
    expires_in: Option<u64>,
    refresh_token: Option<String>,
    id_token: Option<String>,
    scope: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleUserInfo {
    sub: String,
    email: Option<String>,
    email_verified: Option<bool>,
    name: Option<String>,
    picture: Option<String>,
    given_name: Option<String>,
    family_name: Option<String>,
    locale: Option<String>,
}

#[async_trait]
impl SocialLoginProvider for GoogleProvider {
    fn provider(&self) -> SocialProvider {
        SocialProvider::Google
    }

    fn authorization_url(&self, state: &str, nonce: Option<&str>) -> String {
        let scopes = self.config.scopes.join(" ");
        let mut url = format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&access_type=offline&prompt=consent",
            AUTHORIZATION_URL,
            urlencoding::encode(&self.config.client_id),
            urlencoding::encode(&self.config.redirect_uri),
            urlencoding::encode(&scopes),
            urlencoding::encode(state),
        );

        if let Some(nonce) = nonce {
            url.push_str(&format!("&nonce={}", urlencoding::encode(nonce)));
        }

        url
    }

    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError> {
        let params = [
            ("code", code),
            ("client_id", &self.config.client_id),
            ("client_secret", &self.config.client_secret),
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

        let token_response: GoogleTokenResponse = response
            .json()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Failed to parse token: {}", e)))?;

        Ok(OAuthTokens {
            access_token: token_response.access_token,
            refresh_token: token_response.refresh_token,
            expires_in: token_response.expires_in,
            token_type: token_response.token_type,
            id_token: token_response.id_token,
            scopes: token_response
                .scope
                .map(|s| s.split(' ').map(String::from).collect())
                .unwrap_or_default(),
        })
    }

    async fn get_profile(&self, tokens: &OAuthTokens) -> Result<SocialProfile, AuthError> {
        let response = self
            .client
            .get(USERINFO_URL)
            .bearer_auth(&tokens.access_token)
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("UserInfo request failed: {}", e)))?;

        if !response.status().is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AuthError::SocialLoginFailed(format!(
                "Failed to get user info: {}",
                error_body
            )));
        }

        let user_info: GoogleUserInfo = response.json().await.map_err(|e| {
            AuthError::SocialLoginFailed(format!("Failed to parse user info: {}", e))
        })?;

        // Serialize to raw profile first to avoid borrow-after-move
        let raw_profile = serde_json::to_value(&user_info).unwrap_or_default();

        Ok(SocialProfile {
            provider: SocialProvider::Google,
            provider_user_id: user_info.sub,
            email: user_info.email,
            email_verified: user_info.email_verified.unwrap_or(false),
            display_name: user_info.name,
            avatar_url: user_info.picture,
            wechat_union_id: None,
            raw_profile,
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
                .verify_id_token(SocialProvider::Google, id_token, expected_nonce)
                .await?;

            // Convert email_verified which might be missing or a string in some cases
            let email_verified = claims.email_verified.unwrap_or(false);

            return Ok(Some(SocialProfile {
                provider: SocialProvider::Google,
                provider_user_id: claims.sub,
                email: claims.email,
                email_verified,
                display_name: claims.name,
                avatar_url: claims.picture,
                wechat_union_id: None,
                raw_profile: serde_json::json!({}),
            }));
        }

        // Fallback: decode-only mode (insecure, for development only)
        // WARNING: This does NOT verify the signature!
        warn_!(
            "Google ID token decoded without signature verification - \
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
        struct IdTokenClaims {
            sub: String,
            email: Option<String>,
            email_verified: Option<bool>,
            name: Option<String>,
            picture: Option<String>,
            nonce: Option<String>,
        }

        let claims: IdTokenClaims = serde_json::from_slice(&decoded).map_err(|e| {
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

        Ok(Some(SocialProfile {
            provider: SocialProvider::Google,
            provider_user_id: claims.sub,
            email: claims.email,
            email_verified: claims.email_verified.unwrap_or(false),
            display_name: claims.name,
            avatar_url: claims.picture,
            wechat_union_id: None,
            raw_profile: serde_json::json!({}),
        }))
    }
}

// Re-export GoogleUserInfo for serialization
impl Serialize for GoogleUserInfo {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("GoogleUserInfo", 8)?;
        state.serialize_field("sub", &self.sub)?;
        state.serialize_field("email", &self.email)?;
        state.serialize_field("email_verified", &self.email_verified)?;
        state.serialize_field("name", &self.name)?;
        state.serialize_field("picture", &self.picture)?;
        state.serialize_field("given_name", &self.given_name)?;
        state.serialize_field("family_name", &self.family_name)?;
        state.serialize_field("locale", &self.locale)?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_google_provider_creation() {
        let provider = GoogleProvider::with_credentials(
            "client_id".to_string(),
            "client_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        assert_eq!(provider.provider(), SocialProvider::Google);
        assert_eq!(provider.config.scopes.len(), 3);
        assert!(provider.config.scopes.contains(&"openid".to_string()));
    }

    #[test]
    fn test_authorization_url() {
        let provider = GoogleProvider::with_credentials(
            "test_client_id".to_string(),
            "test_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        let url = provider.authorization_url("state123", Some("nonce456"));

        assert!(url.starts_with(AUTHORIZATION_URL));
        assert!(url.contains("client_id=test_client_id"));
        assert!(url.contains("state=state123"));
        assert!(url.contains("nonce=nonce456"));
        assert!(url.contains("response_type=code"));
        assert!(url.contains("scope="));
    }

    #[test]
    fn test_authorization_url_without_nonce() {
        let provider = GoogleProvider::with_credentials(
            "test_client_id".to_string(),
            "test_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        let url = provider.authorization_url("state123", None);

        assert!(!url.contains("nonce="));
    }
}
