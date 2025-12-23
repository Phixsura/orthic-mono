//! Social login providers for orthic-user.
//!
//! Supports OAuth 2.0 based social login for:
//! - Google
//! - GitHub
//! - WeChat (requires enterprise qualification)
//! - Apple Sign In
//!
//! # Feature Flags
//!
//! The `oauth` feature must be enabled to use social login.

// TODO: Implement social login providers
// #[cfg(feature = "oauth")]
// mod google;
// #[cfg(feature = "oauth")]
// mod github;
//
// #[cfg(feature = "oauth")]
// pub use google::GoogleProvider;
// #[cfg(feature = "oauth")]
// pub use github::GitHubProvider;

#[cfg(feature = "oauth")]
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[cfg(feature = "oauth")]
use crate::error::AuthError;
use crate::types::SocialProvider;

/// User profile from a social provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialProfile {
    /// Provider type.
    pub provider: SocialProvider,

    /// Provider's unique user ID.
    pub provider_user_id: String,

    /// User's email (may be absent for some providers).
    pub email: Option<String>,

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

    /// Scopes granted.
    pub scopes: Vec<String>,
}

/// Social login provider trait.
#[cfg_attr(feature = "oauth", async_trait)]
pub trait SocialLoginProvider: Send + Sync {
    /// Get the provider type.
    fn provider(&self) -> SocialProvider;

    /// Generate authorization URL for OAuth flow.
    fn authorization_url(&self, state: &str, redirect_uri: &str) -> String;

    /// Exchange authorization code for tokens.
    #[cfg(feature = "oauth")]
    async fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<OAuthTokens, AuthError>;

    /// Get user profile using access token.
    #[cfg(feature = "oauth")]
    async fn get_profile(&self, access_token: &str) -> Result<SocialProfile, AuthError>;
}

/// Account merge policy when social account maps to existing user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePolicy {
    /// Prompt user to confirm merge.
    Prompt,

    /// Automatically link if email matches.
    AutoLinkByEmail,

    /// Create a new account (may result in duplicates).
    CreateNew,

    /// Reject login if account exists.
    Reject,
}

impl Default for MergePolicy {
    fn default() -> Self {
        MergePolicy::Prompt
    }
}
