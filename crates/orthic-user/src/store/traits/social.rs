//! Social account storage trait.

use async_trait::async_trait;

use crate::error::AuthError;
use crate::types::{SocialAccount, SocialProvider};

/// Data for creating a social account link.
#[derive(Debug, Clone)]
pub struct CreateSocialAccount {
    /// Local user ID to link to.
    pub user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Email from provider.
    pub email: Option<String>,

    /// Display name from provider.
    pub display_name: Option<String>,

    /// Avatar URL from provider.
    pub avatar_url: Option<String>,

    /// Raw profile data (JSON).
    pub raw_profile: Option<serde_json::Value>,

    /// WeChat-specific: UnionID for cross-app identity.
    pub wechat_union_id: Option<String>,
}

/// Social account storage trait.
#[async_trait]
pub trait SocialAccountStore: Send + Sync {
    /// Find a social account by provider and provider user ID.
    async fn find_by_provider_id(
        &self,
        provider: SocialProvider,
        provider_user_id: &str,
    ) -> Result<Option<SocialAccount>, AuthError>;

    /// Find social accounts for a user.
    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<SocialAccount>, AuthError>;

    /// Find by WeChat UnionID (for cross-app WeChat login).
    async fn find_by_wechat_union_id(
        &self,
        union_id: &str,
    ) -> Result<Option<SocialAccount>, AuthError>;

    /// Link a social account to a user.
    async fn link(&self, account: CreateSocialAccount) -> Result<SocialAccount, AuthError>;

    /// Unlink a social account from a user.
    async fn unlink(&self, user_id: &str, provider: SocialProvider) -> Result<(), AuthError>;

    /// Update last login time for a social account.
    async fn update_last_login(&self, id: &str) -> Result<(), AuthError>;

    /// Update social account profile data.
    async fn update_profile(
        &self,
        id: &str,
        display_name: Option<String>,
        avatar_url: Option<String>,
        raw_profile: Option<serde_json::Value>,
    ) -> Result<(), AuthError>;
}

/// Data for creating a social merge token.
#[derive(Debug, Clone)]
pub struct CreateSocialMergeToken {
    /// Existing user ID to merge into.
    pub existing_user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Cached social profile (serialized JSON).
    pub profile_json: serde_json::Value,

    /// Token hash (SHA256).
    pub token_hash: String,

    /// Expiration time.
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Social merge token data.
#[derive(Debug, Clone)]
pub struct SocialMergeToken {
    /// Token ID.
    pub id: String,

    /// Existing user ID to merge into.
    pub existing_user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Cached social profile (serialized JSON).
    pub profile_json: serde_json::Value,

    /// Expiration time.
    pub expires_at: chrono::DateTime<chrono::Utc>,

    /// When the token was used.
    pub used_at: Option<chrono::DateTime<chrono::Utc>>,

    /// Created timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl SocialMergeToken {
    /// Check if token is expired.
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now() > self.expires_at
    }

    /// Check if token is used.
    pub fn is_used(&self) -> bool {
        self.used_at.is_some()
    }
}

/// Social merge token storage trait.
#[async_trait]
pub trait SocialMergeTokenStore: Send + Sync {
    /// Create a new merge token.
    async fn create(&self, token: CreateSocialMergeToken) -> Result<String, AuthError>;

    /// Find a merge token by hash.
    async fn find_by_hash(&self, hash: &str) -> Result<Option<SocialMergeToken>, AuthError>;

    /// Mark token as used.
    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError>;

    /// Clean up expired tokens.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}
