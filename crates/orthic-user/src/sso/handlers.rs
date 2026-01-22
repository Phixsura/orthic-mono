//! HTTP handlers for enterprise SSO.
//!
//! Provides request/response types for SSO endpoints.

use std::sync::Arc;

use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};

use crate::error::AuthError;
use crate::store::{
    IdentityProviderStore, SessionStore, SsoStateStore, UserIdentityStore, UserStore,
};

use super::service::SsoService;
use super::CallbackParams;

// ============================================================
// Handler Configuration
// ============================================================

/// SSO handler configuration.
#[derive(Debug, Clone)]
pub struct SsoHandlerConfig {
    /// Base URL for SSO callbacks.
    pub callback_base_url: String,

    /// Default redirect URL after successful login.
    pub default_redirect_url: String,

    /// Session cookie name.
    pub session_cookie_name: String,

    /// Session TTL in seconds.
    pub session_ttl_secs: u64,
}

impl Default for SsoHandlerConfig {
    fn default() -> Self {
        Self {
            callback_base_url: "http://localhost:3000/auth/sso".to_string(),
            default_redirect_url: "/dashboard".to_string(),
            session_cookie_name: "session".to_string(),
            session_ttl_secs: 86400 * 7, // 7 days
        }
    }
}

// ============================================================
// Request/Response Types
// ============================================================

/// Request to initiate SSO login.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitiateSsoRequest {
    /// Optional redirect URL after login.
    #[serde(default)]
    pub redirect_url: Option<String>,
}

/// Response from initiating SSO login.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitiateSsoResponse {
    /// Authorization URL to redirect the user to.
    pub authorization_url: String,

    /// State token (for debugging).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// Response from SSO callback.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SsoCallbackResponse {
    /// Login successful.
    Success {
        /// User ID.
        user_id: String,

        /// Whether this is a new user.
        is_new_user: bool,

        /// Redirect URL.
        redirect_url: String,

        /// Access token (if using token-based auth).
        #[serde(skip_serializing_if = "Option::is_none")]
        access_token: Option<String>,

        /// Refresh token.
        #[serde(skip_serializing_if = "Option::is_none")]
        refresh_token: Option<String>,
    },

    /// Login failed.
    Error {
        /// Error code.
        code: String,

        /// Error message.
        message: String,

        /// Redirect URL for error page.
        #[serde(skip_serializing_if = "Option::is_none")]
        redirect_url: Option<String>,
    },
}

/// Response listing available SSO providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListProvidersResponse {
    /// Available identity providers.
    pub providers: Vec<ProviderInfo>,
}

/// Identity provider info for listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInfo {
    /// Provider ID.
    pub id: String,

    /// Display name.
    pub name: String,

    /// Protocol (oidc or saml).
    pub protocol: String,

    /// Login URL.
    pub login_url: String,
}

// ============================================================
// Handler
// ============================================================

/// SSO HTTP handler.
///
/// Provides methods that can be called from HTTP routes.
pub struct SsoHandler<I, U, UI, SS, SES>
where
    I: IdentityProviderStore,
    U: UserStore,
    UI: UserIdentityStore,
    SS: SsoStateStore,
    SES: SessionStore,
{
    service: Arc<SsoService<I, U, UI, SS>>,
    session_store: Arc<SES>,
    config: SsoHandlerConfig,
}

impl<I, U, UI, SS, SES> SsoHandler<I, U, UI, SS, SES>
where
    I: IdentityProviderStore,
    U: UserStore,
    UI: UserIdentityStore,
    SS: SsoStateStore,
    SES: SessionStore,
{
    /// Create a new SSO handler.
    pub fn new(
        service: Arc<SsoService<I, U, UI, SS>>,
        session_store: Arc<SES>,
        config: SsoHandlerConfig,
    ) -> Self {
        Self {
            service,
            session_store,
            config,
        }
    }

    /// List available SSO providers for an organization.
    pub async fn list_providers(
        &self,
        organization_id: &str,
    ) -> Result<ListProvidersResponse, AuthError> {
        debug_!(org_id = %organization_id, "Listing SSO providers");
        let providers = self.service.get_providers(organization_id).await?;

        let provider_infos: Vec<ProviderInfo> = providers
            .into_iter()
            .map(|p| ProviderInfo {
                id: p.id.clone(),
                name: p.name.clone(),
                protocol: p.protocol.clone(),
                login_url: format!("{}/{}/login", self.config.callback_base_url, p.id),
            })
            .collect();

        debug_!(org_id = %organization_id, count = provider_infos.len(), "SSO providers listed");
        Ok(ListProvidersResponse {
            providers: provider_infos,
        })
    }

    /// Initiate SSO login.
    ///
    /// Returns a redirect URL to the IdP.
    pub async fn initiate_login(
        &self,
        idp_id: &str,
        request: InitiateSsoRequest,
    ) -> Result<InitiateSsoResponse, AuthError> {
        debug_!(idp_id = %idp_id, redirect_url = ?request.redirect_url, "Initiating SSO login");
        let result = self
            .service
            .initiate_login(idp_id, request.redirect_url)
            .await?;

        info_!(idp_id = %idp_id, "SSO login initiated, redirecting to IdP");
        Ok(InitiateSsoResponse {
            authorization_url: result.authorization_url,
            state: Some(result.state),
        })
    }

    /// Handle SSO callback.
    ///
    /// Creates a session and returns tokens.
    pub async fn handle_callback(
        &self,
        params: CallbackParams,
        ip_address: Option<std::net::IpAddr>,
        user_agent: Option<String>,
    ) -> Result<SsoCallbackResponse, AuthError> {
        debug_!("Processing SSO callback");
        // Handle callback
        let result = match self.service.handle_callback(&params).await {
            Ok(r) => r,
            Err(e) => {
                warn_!(error = %e, "SSO callback failed");
                return Ok(SsoCallbackResponse::Error {
                    code: "sso_failed".to_string(),
                    message: e.to_string(),
                    redirect_url: Some(format!(
                        "{}?error=sso_failed",
                        self.config.default_redirect_url
                    )),
                });
            }
        };

        // Create session
        let session_id = format!("sess_{}", uuid::Uuid::new_v4().simple());
        let expires_at =
            chrono::Utc::now() + chrono::Duration::seconds(self.config.session_ttl_secs as i64);

        let session = self
            .session_store
            .create(crate::store::CreateSession {
                id: session_id,
                user_id: result.user.id.clone(),
                token_hash: generate_token_hash(),
                token_family: generate_token_family(),
                auth_method: crate::types::AuthMethod::Sso,
                organization_id: Some(result.organization_id.clone()),
                ip_address,
                user_agent,
                expires_at,
            })
            .await?;

        let redirect_url = result
            .redirect_url
            .unwrap_or_else(|| self.config.default_redirect_url.clone());

        info_!(user_id = %result.user.id, is_new_user = result.is_new_user, "SSO callback completed, session created");
        Ok(SsoCallbackResponse::Success {
            user_id: result.user.id,
            is_new_user: result.is_new_user,
            redirect_url,
            access_token: None,              // Would be set if using JWT
            refresh_token: Some(session.id), // Session ID as refresh token
        })
    }
}

// ============================================================
// Helper Functions
// ============================================================

/// Generate a random token hash.
///
/// SECURITY (LOW-001 fix): Uses CSPRNG (OsRng) for security-sensitive random values.
/// Required for SOC2, GDPR, and 等保 compliance.
fn generate_token_hash() -> String {
    use rand::rngs::OsRng;
    use rand::Rng;
    use sha2::{Digest, Sha256};

    let random_bytes: [u8; 32] = OsRng.gen();
    let hash = Sha256::digest(random_bytes);
    hex::encode(hash)
}

/// Generate a token family ID.
///
/// SECURITY (LOW-001 fix): Uses CSPRNG (OsRng) for security-sensitive random values.
fn generate_token_family() -> String {
    use rand::rngs::OsRng;
    use rand::Rng;
    let mut rng = OsRng;
    (0..16)
        .map(|_| {
            let idx = rng.gen_range(0..36);
            if idx < 10 {
                (b'0' + idx) as char
            } else {
                (b'a' + idx - 10) as char
            }
        })
        .collect()
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sso_handler_config_default() {
        let config = SsoHandlerConfig::default();
        assert_eq!(config.session_cookie_name, "session");
        assert_eq!(config.session_ttl_secs, 86400 * 7);
    }

    #[test]
    fn test_initiate_sso_request_serialization() {
        let request = InitiateSsoRequest {
            redirect_url: Some("/dashboard".to_string()),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("dashboard"));

        let deserialized: InitiateSsoRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.redirect_url, Some("/dashboard".to_string()));
    }

    #[test]
    fn test_sso_callback_response_success() {
        let response = SsoCallbackResponse::Success {
            user_id: "usr_123".to_string(),
            is_new_user: true,
            redirect_url: "/dashboard".to_string(),
            access_token: None,
            refresh_token: Some("sess_abc".to_string()),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("success"));
        assert!(json.contains("usr_123"));
        assert!(json.contains("is_new_user"));
    }

    #[test]
    fn test_sso_callback_response_error() {
        let response = SsoCallbackResponse::Error {
            code: "invalid_state".to_string(),
            message: "State token expired".to_string(),
            redirect_url: Some("/login?error=sso".to_string()),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("error"));
        assert!(json.contains("invalid_state"));
    }

    #[test]
    fn test_list_providers_response() {
        let response = ListProvidersResponse {
            providers: vec![ProviderInfo {
                id: "idp_okta".to_string(),
                name: "Okta".to_string(),
                protocol: "oidc".to_string(),
                login_url: "/auth/sso/idp_okta/login".to_string(),
            }],
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("Okta"));
        assert!(json.contains("oidc"));
    }

    #[test]
    fn test_generate_token_hash() {
        let hash1 = generate_token_hash();
        let hash2 = generate_token_hash();

        assert_eq!(hash1.len(), 64); // SHA256 hex
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_generate_token_family() {
        let family = generate_token_family();
        assert_eq!(family.len(), 16);
        assert!(family.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
