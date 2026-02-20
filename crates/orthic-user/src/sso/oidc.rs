//! OpenID Connect (OIDC) provider implementation.
//!
//! Uses the `openidconnect` crate to handle the full OIDC flow including:
//! - Discovery (fetching provider metadata from .well-known/openid-configuration)
//! - Authorization URL generation
//! - Token exchange
//! - ID Token validation
//!
//! # Supported IdPs
//!
//! - Okta
//! - Azure AD / Entra ID
//! - Auth0
//! - Google Workspace
//! - Keycloak
//! - Any standard OIDC provider

use std::time::Duration;

use async_trait::async_trait;
use openidconnect::core::{
    CoreAuthenticationFlow, CoreClient, CoreIdTokenClaims, CoreIdTokenVerifier,
    CoreProviderMetadata, CoreTokenResponse,
};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl, Nonce, OAuth2TokenResponse,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
};
use tokio::sync::OnceCell;

use orthic_telemetry::{debug_, info_, warn_};

use super::{CallbackParams, SsoAuthResult, SsoProvider, SsoUserInfo};
use crate::error::AuthError;
use crate::types::{IdentityProvider, SsoProtocol};

/// Default timeout for OIDC discovery (30 seconds).
const DEFAULT_DISCOVERY_TIMEOUT_SECS: u64 = 30;

// ============================================================
// OIDC Provider
// ============================================================

/// OpenID Connect provider.
///
/// Handles the complete OIDC authentication flow for enterprise SSO.
pub struct OidcProvider {
    /// Identity provider configuration from database.
    idp: IdentityProvider,

    /// OIDC client (lazily initialized after discovery).
    /// Uses OnceCell to ensure single initialization even under concurrent access.
    client: OnceCell<CoreClient>,

    /// Redirect URI for callbacks.
    redirect_uri: String,

    /// Client secret (decrypted).
    client_secret: String,

    /// Discovery timeout (configurable).
    discovery_timeout: Duration,
}

impl OidcProvider {
    /// Create a new OIDC provider with default settings.
    ///
    /// # Arguments
    /// * `idp` - Identity provider configuration
    /// * `client_secret` - Decrypted client secret
    /// * `redirect_uri` - Callback URL for OIDC flow
    pub fn new(idp: IdentityProvider, client_secret: String, redirect_uri: String) -> Self {
        Self {
            idp,
            client: OnceCell::new(),
            redirect_uri,
            client_secret,
            discovery_timeout: Duration::from_secs(DEFAULT_DISCOVERY_TIMEOUT_SECS),
        }
    }

    /// Create a new OIDC provider with custom discovery timeout.
    ///
    /// # Arguments
    /// * `idp` - Identity provider configuration
    /// * `client_secret` - Decrypted client secret
    /// * `redirect_uri` - Callback URL for OIDC flow
    /// * `discovery_timeout` - Timeout for OIDC discovery requests
    pub fn with_timeout(
        idp: IdentityProvider,
        client_secret: String,
        redirect_uri: String,
        discovery_timeout: Duration,
    ) -> Self {
        Self {
            idp,
            client: OnceCell::new(),
            redirect_uri,
            client_secret,
            discovery_timeout,
        }
    }

    /// Perform OIDC discovery and initialize the client.
    ///
    /// Uses `OnceCell` to ensure only one initialization happens even if
    /// multiple tasks call this method concurrently.
    async fn ensure_client(&self) -> Result<CoreClient, AuthError> {
        self.client
            .get_or_try_init(|| async { self.do_discovery().await })
            .await
            .cloned()
    }

    /// Perform the actual OIDC discovery.
    async fn do_discovery(&self) -> Result<CoreClient, AuthError> {
        let issuer_url =
            self.idp.oidc_issuer_url.as_ref().ok_or_else(|| {
                AuthError::SsoFailed("OIDC issuer URL not configured".to_string())
            })?;

        let client_id = self
            .idp
            .oidc_client_id
            .as_ref()
            .ok_or_else(|| AuthError::SsoFailed("OIDC client ID not configured".to_string()))?;

        debug_!(idp_id = %self.idp.id, issuer = %issuer_url, "Starting OIDC discovery");

        let issuer = IssuerUrl::new(issuer_url.clone())
            .map_err(|e| AuthError::SsoFailed(format!("Invalid issuer URL: {}", e)))?;

        // Fetch provider metadata using the async HTTP client with configurable timeout
        let discovery_future =
            CoreProviderMetadata::discover_async(issuer, openidconnect::reqwest::async_http_client);
        let provider_metadata = tokio::time::timeout(self.discovery_timeout, discovery_future)
            .await
            .map_err(|_| {
                warn_!(idp_id = %self.idp.id, timeout_secs = self.discovery_timeout.as_secs(), "OIDC discovery timed out");
                AuthError::SsoFailed(format!(
                    "OIDC discovery timed out after {} seconds",
                    self.discovery_timeout.as_secs()
                ))
            })?
            .map_err(|e| {
                warn_!(idp_id = %self.idp.id, error = %e, "OIDC discovery failed");
                AuthError::SsoFailed(format!("OIDC discovery failed: {}", e))
            })?;

        // Build client
        let redirect_url = RedirectUrl::new(self.redirect_uri.clone())
            .map_err(|e| AuthError::SsoFailed(format!("Invalid redirect URI: {}", e)))?;

        let client = CoreClient::from_provider_metadata(
            provider_metadata,
            ClientId::new(client_id.clone()),
            Some(ClientSecret::new(self.client_secret.clone())),
        )
        .set_redirect_uri(redirect_url);

        info_!(idp_id = %self.idp.id, "OIDC discovery completed");
        Ok(client)
    }

    /// Exchange authorization code for tokens.
    async fn exchange_code(
        &self,
        code: &str,
        pkce_verifier: Option<PkceCodeVerifier>,
    ) -> Result<CoreTokenResponse, AuthError> {
        debug_!(idp_id = %self.idp.id, "Exchanging authorization code for tokens");
        let client = self.ensure_client().await?;

        let mut token_request = client.exchange_code(AuthorizationCode::new(code.to_string()));

        if let Some(verifier) = pkce_verifier {
            token_request = token_request.set_pkce_verifier(verifier);
        }

        let token_response = token_request
            .request_async(openidconnect::reqwest::async_http_client)
            .await
            .map_err(|e| {
                warn_!(idp_id = %self.idp.id, error = %e, "Token exchange failed");
                AuthError::SsoFailed(format!("Token exchange failed: {}", e))
            })?;

        debug_!(idp_id = %self.idp.id, "Token exchange successful");
        Ok(token_response)
    }

    /// Verify ID token and extract claims.
    async fn verify_id_token(
        &self,
        token_response: &CoreTokenResponse,
        expected_nonce: Option<&Nonce>,
    ) -> Result<CoreIdTokenClaims, AuthError> {
        debug_!(idp_id = %self.idp.id, "Verifying ID token");
        let client = self.ensure_client().await?;

        let id_token = token_response
            .id_token()
            .ok_or_else(|| {
                warn_!(idp_id = %self.idp.id, "No ID token in response");
                AuthError::SsoFailed("No ID token in response".to_string())
            })?;

        // Create verifier
        let verifier: CoreIdTokenVerifier<'_> = client.id_token_verifier();

        // Verify the token with nonce validation
        let claims = id_token
            .claims(&verifier, |actual_nonce: Option<&Nonce>| {
                // If we have an expected nonce, verify it matches
                match (expected_nonce, actual_nonce) {
                    (Some(expected), Some(actual)) if expected.secret() == actual.secret() => {
                        Ok(())
                    }
                    (Some(_), Some(_)) => Err("Nonce mismatch".to_string()),
                    (Some(_), None) => Err("Missing nonce in ID token".to_string()),
                    (None, _) => Ok(()), // No nonce expected, skip validation
                }
            })
            .map_err(|e| {
                warn_!(idp_id = %self.idp.id, error = %e, "ID token verification failed");
                AuthError::SsoFailed(format!("ID token verification failed: {}", e))
            })?;

        debug_!(idp_id = %self.idp.id, subject = %claims.subject(), "ID token verified");
        Ok(claims.clone())
    }

    /// Convert OIDC claims to SsoUserInfo.
    fn claims_to_user_info(&self, claims: &CoreIdTokenClaims) -> SsoUserInfo {
        SsoUserInfo {
            subject: claims.subject().to_string(),
            email: claims.email().map(|e| e.to_string()),
            email_verified: claims.email_verified(),
            name: claims
                .name()
                .and_then(|n| n.get(None))
                .map(|n| n.to_string()),
            given_name: claims
                .given_name()
                .and_then(|n| n.get(None))
                .map(|n| n.to_string()),
            family_name: claims
                .family_name()
                .and_then(|n| n.get(None))
                .map(|n| n.to_string()),
            picture: claims
                .picture()
                .and_then(|p| p.get(None))
                .map(|p| p.to_string()),
            groups: self.extract_groups(claims),
            raw_claims: serde_json::to_value(claims).unwrap_or_default(),
        }
    }

    /// Extract groups from claims (common claim names).
    fn extract_groups(&self, claims: &CoreIdTokenClaims) -> Vec<String> {
        let raw = serde_json::to_value(claims).unwrap_or_default();

        // Try common group claim names: "groups", "roles"
        if let Some(groups) = raw.get("groups").and_then(|g| g.as_array()) {
            return groups
                .iter()
                .filter_map(|g| g.as_str().map(String::from))
                .collect();
        }

        // Check for namespaced claims (Auth0 style)
        if let Some(obj) = raw.as_object() {
            for (key, value) in obj {
                if key.ends_with("/groups") || key.ends_with("/roles") {
                    if let Some(arr) = value.as_array() {
                        return arr
                            .iter()
                            .filter_map(|g| g.as_str().map(String::from))
                            .collect();
                    }
                }
            }
        }

        Vec::new()
    }
}

#[async_trait]
impl SsoProvider for OidcProvider {
    fn protocol(&self) -> SsoProtocol {
        SsoProtocol::Oidc
    }

    fn idp(&self) -> &IdentityProvider {
        &self.idp
    }

    async fn login_url(&self, state: &str, _redirect_uri: &str) -> Result<String, AuthError> {
        let client = self.ensure_client().await?;

        // Build scopes
        let scopes: Vec<Scope> = self
            .idp
            .oidc_scopes
            .as_ref()
            .map(|s| s.iter().map(|scope| Scope::new(scope.clone())).collect())
            .unwrap_or_default();

        // Generate PKCE challenge
        let (pkce_challenge, _pkce_verifier) = PkceCodeChallenge::new_random_sha256();

        // Clone state for the closure
        let state_owned = state.to_string();

        // Build authorization URL
        let mut auth_request = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                move || CsrfToken::new(state_owned.clone()),
                Nonce::new_random,
            )
            .set_pkce_challenge(pkce_challenge);

        for scope in scopes {
            auth_request = auth_request.add_scope(scope);
        }

        let (auth_url, _csrf_token, _nonce) = auth_request.url();

        Ok(auth_url.to_string())
    }

    async fn authenticate(
        &self,
        callback_params: &CallbackParams,
    ) -> Result<SsoAuthResult, AuthError> {
        debug_!(idp_id = %self.idp.id, "Processing OIDC authentication callback");

        // Check for errors from IdP
        if callback_params.has_error() {
            let error_msg = callback_params
                .error_message()
                .unwrap_or_else(|| "Authentication failed at IdP".to_string());
            warn_!(idp_id = %self.idp.id, error = %error_msg, "OIDC authentication failed at IdP");
            return Err(AuthError::SsoFailed(error_msg));
        }

        // Get authorization code
        let code = callback_params
            .code
            .as_ref()
            .ok_or_else(|| {
                warn_!(idp_id = %self.idp.id, "No authorization code in callback");
                AuthError::SsoFailed("No authorization code in callback".to_string())
            })?;

        // Get PKCE verifier from callback params (populated from state store)
        let pkce_verifier = callback_params
            .pkce_verifier
            .as_ref()
            .map(|v| PkceCodeVerifier::new(v.clone()));

        // Exchange code for tokens with PKCE verifier
        let token_response = self.exchange_code(code, pkce_verifier).await?;

        // Get expected nonce from callback params (populated from state store)
        let expected_nonce = callback_params
            .nonce
            .as_ref()
            .map(|n| Nonce::new(n.clone()));

        // Verify ID token with nonce
        let claims = self
            .verify_id_token(&token_response, expected_nonce.as_ref())
            .await?;

        // Convert to user info
        let user_info = self.claims_to_user_info(&claims);

        info_!(idp_id = %self.idp.id, subject = %user_info.subject, email = ?user_info.email, "OIDC authentication completed");
        Ok(SsoAuthResult {
            user_info,
            id_token: token_response.id_token().map(|t| t.to_string()),
            access_token: Some(token_response.access_token().secret().clone()),
            refresh_token: token_response.refresh_token().map(|t| t.secret().clone()),
        })
    }
}

// ============================================================
// OIDC State for PKCE and Nonce
// ============================================================

/// OIDC authentication state.
///
/// Stores PKCE verifier and nonce for secure authentication.
#[derive(Debug, Clone)]
pub struct OidcAuthState {
    /// PKCE code verifier.
    pub pkce_verifier: String,

    /// Nonce for ID token validation.
    pub nonce: String,

    /// Identity provider ID.
    pub idp_id: String,

    /// Organization ID.
    pub organization_id: String,

    /// Original redirect URL after login.
    pub redirect_url: Option<String>,

    /// Created timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,

    /// Expiration timestamp.
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

impl OidcAuthState {
    /// Create a new OIDC auth state.
    pub fn new(idp_id: String, organization_id: String, redirect_url: Option<String>) -> Self {
        use chrono::{Duration, Utc};

        let (_pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
        let nonce = Nonce::new_random();
        let now = Utc::now();

        Self {
            pkce_verifier: pkce_verifier.secret().clone(),
            nonce: nonce.secret().clone(),
            idp_id,
            organization_id,
            redirect_url,
            created_at: now,
            expires_at: now + Duration::minutes(10),
        }
    }

    /// Check if expired.
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now() > self.expires_at
    }

    /// Get PKCE verifier.
    pub fn pkce_verifier(&self) -> PkceCodeVerifier {
        PkceCodeVerifier::new(self.pkce_verifier.clone())
    }

    /// Get nonce.
    pub fn nonce(&self) -> Nonce {
        Nonce::new(self.nonce.clone())
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_idp() -> IdentityProvider {
        IdentityProvider {
            id: "idp_test123".to_string(),
            organization_id: "org_test".to_string(),
            name: "Test OIDC Provider".to_string(),
            protocol: "oidc".to_string(),
            status: "active".to_string(),
            nonce: None,
            oidc_issuer_url: Some("https://example.okta.com".to_string()),
            oidc_client_id: Some("test_client_id".to_string()),
            oidc_client_secret: None,
            oidc_client_secret_encrypted: None,
            oidc_client_secret_nonce: None,
            oidc_scopes: Some(vec![
                "openid".to_string(),
                "email".to_string(),
                "profile".to_string(),
            ]),
            saml_entity_id: None,
            saml_sso_url: None,
            saml_slo_url: None,
            saml_certificate: None,
            saml_nameid_format: Some("emailAddress".to_string()),
            saml_sign_requests: Some(false),
            saml_require_signed_response: Some(true),
            auto_provision_users: Some(true),
            default_role_id: None,
            email_domains: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn test_oidc_provider_creation() {
        let idp = create_test_idp();
        let provider = OidcProvider::new(
            idp.clone(),
            "test_secret".to_string(),
            "https://app.example.com/auth/sso/callback".to_string(),
        );

        assert_eq!(provider.protocol(), SsoProtocol::Oidc);
        assert_eq!(provider.idp().id, "idp_test123");
    }

    #[test]
    fn test_oidc_auth_state() {
        let state = OidcAuthState::new(
            "idp_test".to_string(),
            "org_test".to_string(),
            Some("/dashboard".to_string()),
        );

        assert!(!state.is_expired());
        assert!(!state.pkce_verifier.is_empty());
        assert!(!state.nonce.is_empty());
        assert_eq!(state.idp_id, "idp_test");
    }

    #[test]
    fn test_callback_params_error() {
        let params = CallbackParams {
            state: Some("state123".to_string()),
            error: Some("access_denied".to_string()),
            error_description: Some("User cancelled".to_string()),
            ..Default::default()
        };

        assert!(params.has_error());
        assert_eq!(
            params.error_message(),
            Some("access_denied: User cancelled".to_string())
        );
    }

    #[test]
    fn test_callback_params_success() {
        let params = CallbackParams {
            code: Some("auth_code_123".to_string()),
            state: Some("state123".to_string()),
            ..Default::default()
        };

        assert!(!params.has_error());
        assert!(params.error_message().is_none());
    }

    #[test]
    fn test_callback_params_with_pkce_and_nonce() {
        // Test that PKCE verifier and nonce can be set
        let params = CallbackParams {
            code: Some("auth_code".to_string()),
            state: Some("state_token".to_string()),
            pkce_verifier: Some("pkce_verifier_value".to_string()),
            nonce: Some("nonce_value".to_string()),
            ..Default::default()
        };

        assert_eq!(
            params.pkce_verifier,
            Some("pkce_verifier_value".to_string())
        );
        assert_eq!(params.nonce, Some("nonce_value".to_string()));
    }

    #[test]
    fn test_callback_params_default() {
        // Default should have all None values
        let params = CallbackParams::default();

        assert!(params.code.is_none());
        assert!(params.state.is_none());
        assert!(params.saml_response.is_none());
        assert!(params.relay_state.is_none());
        assert!(params.error.is_none());
        assert!(params.error_description.is_none());
        assert!(params.pkce_verifier.is_none());
        assert!(params.nonce.is_none());
    }

    #[test]
    fn test_oidc_auth_state_pkce_and_nonce() {
        let state = OidcAuthState::new("idp_test".to_string(), "org_test".to_string(), None);

        // PKCE verifier should be non-empty and reasonable length
        assert!(!state.pkce_verifier.is_empty());
        assert!(
            state.pkce_verifier.len() >= 32,
            "PKCE verifier should be at least 32 chars"
        );

        // Nonce should be non-empty
        assert!(!state.nonce.is_empty());
        assert!(state.nonce.len() >= 16, "Nonce should be at least 16 chars");

        // Can convert to openidconnect types
        let pkce = state.pkce_verifier();
        assert!(!pkce.secret().is_empty());

        let nonce = state.nonce();
        assert!(!nonce.secret().is_empty());
    }

    #[test]
    fn test_oidc_auth_state_uniqueness() {
        // Each state should have unique PKCE and nonce
        let state1 = OidcAuthState::new("idp".to_string(), "org".to_string(), None);
        let state2 = OidcAuthState::new("idp".to_string(), "org".to_string(), None);

        assert_ne!(
            state1.pkce_verifier, state2.pkce_verifier,
            "PKCE verifiers should be unique"
        );
        assert_ne!(state1.nonce, state2.nonce, "Nonces should be unique");
    }

    #[test]
    fn test_sso_user_info_serialization() {
        let user_info = SsoUserInfo {
            subject: "user123".to_string(),
            email: Some("user@example.com".to_string()),
            email_verified: Some(true),
            name: Some("Test User".to_string()),
            given_name: Some("Test".to_string()),
            family_name: Some("User".to_string()),
            picture: Some("https://example.com/avatar.jpg".to_string()),
            groups: vec!["admin".to_string(), "users".to_string()],
            raw_claims: serde_json::json!({"sub": "user123"}),
        };

        let json = serde_json::to_string(&user_info).unwrap();
        assert!(json.contains("user123"));
        assert!(json.contains("user@example.com"));

        let deserialized: SsoUserInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.subject, "user123");
        assert_eq!(deserialized.groups.len(), 2);
    }
}
