//! Social login providers for orthic-user.
//!
//! Supports OAuth 2.0 based social login for:
//! - Google (海外用户)
//! - GitHub (开发者用户)
//! - WeChat (国内 C 端，需企业资质)
//! - Apple Sign In (iOS 用户)
//!
//! # Feature Flags
//!
//! The `oauth` feature must be enabled to use social login providers.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │ Social Login Flow                                           │
//! │                                                             │
//! │ 1. Frontend → GET /auth/social/{provider}/login             │
//! │    ← 302 Redirect to provider's authorization URL           │
//! │                                                             │
//! │ 2. User authenticates at provider                           │
//! │                                                             │
//! │ 3. Provider → GET /auth/social/{provider}/callback?code=... │
//! │    ← Exchange code for tokens                               │
//! │    ← Fetch user profile                                     │
//! │    ← Link or create account                                 │
//! │    ← Issue JWT tokens                                       │
//! └─────────────────────────────────────────────────────────────┘
//! ```

#[cfg(feature = "oauth")]
mod google;
#[cfg(feature = "oauth")]
mod github;
#[cfg(feature = "oauth")]
mod wechat;
#[cfg(feature = "oauth")]
mod apple;
#[cfg(feature = "oauth")]
mod jwks_verifier;
mod service;
mod handlers;

#[cfg(feature = "oauth")]
pub use google::GoogleProvider;
#[cfg(feature = "oauth")]
pub use github::GitHubProvider;
#[cfg(feature = "oauth")]
pub use wechat::WeChatProvider;
#[cfg(feature = "oauth")]
pub use apple::AppleProvider;
#[cfg(feature = "oauth")]
pub use jwks_verifier::{JwksVerifier, ProviderJwksConfig, IdTokenClaims};

pub use service::{SocialLoginService, SocialLoginConfig, AccountLinkResult};
pub use handlers::{
    SocialLoginHandler, SocialHandlerConfig,
    InitiateLoginRequest, InitiateLoginResponse,
    CallbackParams, CallbackResponse,
    ConfirmMergeRequest, ConfirmMergeResponse,
    UnlinkRequest, UnlinkResponse,
    LinkedAccountInfo,
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::AuthError;
use crate::types::SocialProvider;

// ============================================================
// Core Types
// ============================================================

/// User profile from a social provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialProfile {
    /// Provider type.
    pub provider: SocialProvider,

    /// Provider's unique user ID.
    pub provider_user_id: String,

    /// User's email (may be absent for some providers).
    pub email: Option<String>,

    /// Whether email is verified by the provider.
    pub email_verified: bool,

    /// Display name.
    pub display_name: Option<String>,

    /// Avatar URL.
    pub avatar_url: Option<String>,

    /// WeChat-specific: UnionID for cross-app identity.
    pub wechat_union_id: Option<String>,

    /// Raw profile data from the provider.
    pub raw_profile: serde_json::Value,
}

/// OAuth 2.0 tokens from a provider.
#[derive(Debug, Clone)]
pub struct OAuthTokens {
    /// Access token.
    pub access_token: String,

    /// Refresh token (optional).
    pub refresh_token: Option<String>,

    /// Token expiration (seconds from now).
    pub expires_in: Option<u64>,

    /// Token type (usually "Bearer").
    pub token_type: String,

    /// ID token (for OIDC providers like Google).
    pub id_token: Option<String>,

    /// Scopes granted.
    pub scopes: Vec<String>,
}

/// OAuth provider configuration.
#[derive(Debug, Clone)]
pub struct OAuthConfig {
    /// OAuth client ID.
    pub client_id: String,

    /// OAuth client secret.
    pub client_secret: String,

    /// Redirect URI after authentication.
    pub redirect_uri: String,

    /// Requested scopes.
    pub scopes: Vec<String>,
}

// ============================================================
// Provider Trait
// ============================================================

/// Social login provider trait.
///
/// Each provider (Google, GitHub, etc.) implements this trait to handle
/// the OAuth 2.0 flow specific to that provider.
#[async_trait]
pub trait SocialLoginProvider: Send + Sync {
    /// Get the provider type.
    fn provider(&self) -> SocialProvider;

    /// Generate authorization URL for OAuth flow.
    ///
    /// # Arguments
    /// * `state` - CSRF protection token (should be random and stored in session)
    /// * `nonce` - Optional nonce for OIDC providers
    ///
    /// # Returns
    /// The full authorization URL to redirect the user to.
    fn authorization_url(&self, state: &str, nonce: Option<&str>) -> String;

    /// Exchange authorization code for tokens.
    ///
    /// # Arguments
    /// * `code` - Authorization code from the callback
    ///
    /// # Returns
    /// OAuth tokens including access_token and optionally refresh_token/id_token.
    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError>;

    /// Get user profile using access token.
    ///
    /// # Arguments
    /// * `tokens` - OAuth tokens from exchange_code
    ///
    /// # Returns
    /// Normalized user profile from the provider.
    async fn get_profile(&self, tokens: &OAuthTokens) -> Result<SocialProfile, AuthError>;

    /// Validate and decode ID token (for OIDC providers).
    ///
    /// # Arguments
    /// * `id_token` - The ID token to decode
    /// * `expected_nonce` - Expected nonce value for replay attack prevention
    ///
    /// Default implementation returns None (not an OIDC provider).
    async fn decode_id_token(
        &self,
        _id_token: &str,
        _expected_nonce: Option<&str>,
    ) -> Result<Option<SocialProfile>, AuthError> {
        Ok(None)
    }
}

// ============================================================
// Account Merge Policy
// ============================================================

/// Account merge policy when social account maps to existing user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergePolicy {
    /// Prompt user to confirm merge (most secure).
    Prompt,

    /// Automatically link if email matches and is verified.
    AutoLinkByEmail,

    /// Create a new account (may result in duplicates).
    CreateNew,

    /// Reject login if account with same email exists.
    Reject,
}

impl Default for MergePolicy {
    fn default() -> Self {
        MergePolicy::Prompt
    }
}

/// Result of attempting to link a social account.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LinkResult {
    /// Account linked successfully to existing user.
    Linked { user_id: String },

    /// New user created and social account linked.
    Created { user_id: String },

    /// Existing account found, user must confirm merge.
    MergeRequired {
        existing_user_id: String,
        existing_email: String,
        merge_token: String,
    },

    /// Cannot link - account already linked to different user.
    AlreadyLinked { linked_user_id: String },

    /// Cannot link - email conflict and policy rejects merge.
    EmailConflict { existing_email: String },
}

// ============================================================
// OAuth State Management
// ============================================================

/// OAuth state for CSRF protection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthState {
    /// Random state token.
    pub state: String,

    /// Nonce for OIDC.
    pub nonce: Option<String>,

    /// Provider being used.
    pub provider: SocialProvider,

    /// Original redirect URL after login.
    pub redirect_url: Option<String>,

    /// Creation timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,

    /// Expiration (typically 10 minutes).
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

impl OAuthState {
    /// Create a new OAuth state.
    pub fn new(provider: SocialProvider, redirect_url: Option<String>) -> Self {
        use chrono::{Duration, Utc};
        use rand::Rng;

        let mut rng = rand::thread_rng();
        let state: String = (0..32)
            .map(|_| {
                let idx = rng.gen_range(0..36);
                if idx < 10 {
                    (b'0' + idx) as char
                } else {
                    (b'a' + idx - 10) as char
                }
            })
            .collect();

        let nonce: String = (0..32)
            .map(|_| {
                let idx = rng.gen_range(0..36);
                if idx < 10 {
                    (b'0' + idx) as char
                } else {
                    (b'a' + idx - 10) as char
                }
            })
            .collect();

        let now = Utc::now();

        Self {
            state,
            nonce: Some(nonce),
            provider,
            redirect_url,
            created_at: now,
            expires_at: now + Duration::minutes(10),
        }
    }

    /// Check if the state has expired.
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now() > self.expires_at
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_policy_default() {
        assert_eq!(MergePolicy::default(), MergePolicy::Prompt);
    }

    #[test]
    fn test_oauth_state_new() {
        let state = OAuthState::new(SocialProvider::Google, Some("/dashboard".to_string()));

        assert_eq!(state.provider, SocialProvider::Google);
        assert_eq!(state.redirect_url, Some("/dashboard".to_string()));
        assert_eq!(state.state.len(), 32);
        assert!(state.nonce.is_some());
        assert!(!state.is_expired());
    }

    #[test]
    fn test_oauth_state_expiration() {
        use chrono::{Duration, Utc};

        let mut state = OAuthState::new(SocialProvider::GitHub, None);
        state.expires_at = Utc::now() - Duration::minutes(1);

        assert!(state.is_expired());
    }

    #[test]
    fn test_social_profile_serialization() {
        let profile = SocialProfile {
            provider: SocialProvider::Google,
            provider_user_id: "123456".to_string(),
            email: Some("user@example.com".to_string()),
            email_verified: true,
            display_name: Some("Test User".to_string()),
            avatar_url: Some("https://example.com/avatar.jpg".to_string()),
            wechat_union_id: None,
            raw_profile: serde_json::json!({"sub": "123456"}),
        };

        let json = serde_json::to_string(&profile).unwrap();
        assert!(json.contains("google"));
        assert!(json.contains("user@example.com"));

        let deserialized: SocialProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.provider, SocialProvider::Google);
        assert_eq!(deserialized.email, Some("user@example.com".to_string()));
    }

    #[test]
    fn test_link_result_serialization() {
        let result = LinkResult::MergeRequired {
            existing_user_id: "usr_123".to_string(),
            existing_email: "user@example.com".to_string(),
            merge_token: "token_abc".to_string(),
        };

        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("merge_required"));
        assert!(json.contains("usr_123"));
    }
}
