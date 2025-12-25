//! Enterprise SSO providers for orthic-user.
//!
//! Supports:
//! - OpenID Connect (OIDC) - Modern cloud IdPs (Okta, Azure AD, Auth0)
//! - SAML 2.0 - Traditional enterprise IdPs (ADFS, PingFederate)
//!
//! # Architecture
//!
//! Unlike social login (platform-wide), SSO is configured per-organization.
//! Each organization can have multiple identity providers.
//!
//! # Feature Flags
//!
//! - `oidc`: Enable OIDC provider support (requires `openidconnect` crate)

// OIDC provider implementation (requires openidconnect crate)
#[cfg(feature = "oidc")]
mod oidc;
mod saml;
mod service;
mod handlers;
pub mod signature;
pub mod scim;
pub mod logout;

#[cfg(feature = "oidc")]
pub use oidc::{OidcProvider, OidcAuthState};
pub use saml::{SamlProvider, SamlAssertion};
pub use service::{SsoService, SsoServiceConfig};
pub use signature::{verify_saml_signature, SignatureVerificationResult};
pub use scim::{ScimUser, ScimGroup, ScimListResponse, ScimError, ScimServiceProviderConfig};
pub use handlers::{
    SsoHandler, SsoHandlerConfig,
    InitiateSsoRequest, InitiateSsoResponse,
    SsoCallbackResponse, ListProvidersResponse,
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::AuthError;
use crate::types::{IdentityProvider, SsoProtocol};

/// User info from SSO authentication.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoUserInfo {
    /// Subject identifier from the IdP.
    pub subject: String,

    /// User's email.
    pub email: Option<String>,

    /// Email verified flag.
    pub email_verified: Option<bool>,

    /// Display name.
    pub name: Option<String>,

    /// Given name.
    pub given_name: Option<String>,

    /// Family name.
    pub family_name: Option<String>,

    /// Avatar URL.
    pub picture: Option<String>,

    /// Groups/roles from the IdP.
    pub groups: Vec<String>,

    /// Raw claims from the IdP.
    pub raw_claims: serde_json::Value,
}

/// SSO authentication result.
#[derive(Debug, Clone)]
pub struct SsoAuthResult {
    /// User information.
    pub user_info: SsoUserInfo,

    /// ID token (for OIDC).
    pub id_token: Option<String>,

    /// Access token.
    pub access_token: Option<String>,

    /// Refresh token (optional).
    pub refresh_token: Option<String>,
}

/// OIDC provider configuration (runtime).
#[derive(Debug, Clone)]
pub struct OidcConfig {
    /// IdP configuration from database.
    pub idp: IdentityProvider,

    /// Discovered issuer metadata.
    pub issuer_url: String,

    /// Authorization endpoint.
    pub authorization_endpoint: String,

    /// Token endpoint.
    pub token_endpoint: String,

    /// UserInfo endpoint.
    pub userinfo_endpoint: Option<String>,

    /// JWKS URI for token validation.
    pub jwks_uri: String,
}

/// SSO provider trait.
#[async_trait]
pub trait SsoProvider: Send + Sync {
    /// Get the SSO protocol.
    fn protocol(&self) -> SsoProtocol;

    /// Get the identity provider configuration.
    fn idp(&self) -> &IdentityProvider;

    /// Generate login URL.
    async fn login_url(&self, state: &str, redirect_uri: &str) -> Result<String, AuthError>;

    /// Handle callback and authenticate.
    async fn authenticate(
        &self,
        callback_params: &CallbackParams,
    ) -> Result<SsoAuthResult, AuthError>;
}

/// Callback parameters from SSO redirect.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CallbackParams {
    /// Authorization code (OIDC).
    pub code: Option<String>,

    /// State parameter for CSRF protection.
    pub state: Option<String>,

    /// SAML Response (base64 encoded).
    pub saml_response: Option<String>,

    /// Relay state (SAML).
    pub relay_state: Option<String>,

    /// Error code (if authentication failed at IdP).
    pub error: Option<String>,

    /// Error description.
    pub error_description: Option<String>,

    /// PKCE code verifier (populated from state store, not from HTTP params).
    #[serde(skip)]
    pub pkce_verifier: Option<String>,

    /// Nonce for ID token validation (populated from state store, not from HTTP params).
    #[serde(skip)]
    pub nonce: Option<String>,
}

impl CallbackParams {
    /// Check if callback contains an error.
    pub fn has_error(&self) -> bool {
        self.error.is_some()
    }

    /// Get error message.
    pub fn error_message(&self) -> Option<String> {
        match (&self.error, &self.error_description) {
            (Some(code), Some(desc)) => Some(format!("{}: {}", code, desc)),
            (Some(code), None) => Some(code.clone()),
            _ => None,
        }
    }
}

/// Just-in-Time (JIT) provisioning options.
#[derive(Debug, Clone, Default)]
pub struct JitProvisioningOptions {
    /// Create user if not exists.
    pub create_user: bool,

    /// Update user profile on each login.
    pub update_profile: bool,

    /// Default role for new users.
    pub default_role: Option<String>,

    /// Sync groups from IdP to roles.
    pub sync_groups: bool,

    /// Group to role mapping.
    pub group_role_mapping: std::collections::HashMap<String, String>,
}
