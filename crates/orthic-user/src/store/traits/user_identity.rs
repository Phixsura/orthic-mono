//! User identity (SSO linking) storage trait.

use async_trait::async_trait;

use crate::error::AuthError;
use crate::types::UserIdentity;

/// Parameters for creating a user identity (SSO link).
#[derive(Debug, Clone)]
pub struct CreateUserIdentity {
    /// Local user ID.
    pub user_id: String,

    /// Identity provider ID.
    pub provider_id: String,

    /// Subject identifier from the IdP.
    pub subject: String,

    /// User's email from the IdP.
    pub email: Option<String>,

    /// Raw profile data from the IdP.
    pub raw_profile: serde_json::Value,
}

/// User identity storage trait.
#[async_trait]
pub trait UserIdentityStore: Send + Sync {
    /// Find a user identity by provider and subject.
    async fn find_by_provider_subject(
        &self,
        provider_id: &str,
        subject: &str,
    ) -> Result<Option<UserIdentity>, AuthError>;

    /// Find all identities for a user.
    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<UserIdentity>, AuthError>;

    /// Create a new user identity.
    async fn create(&self, identity: CreateUserIdentity) -> Result<UserIdentity, AuthError>;

    /// Update last login time.
    async fn update_last_login(&self, id: &str) -> Result<(), AuthError>;

    /// Update profile data.
    async fn update_profile(
        &self,
        id: &str,
        raw_profile: serde_json::Value,
    ) -> Result<(), AuthError>;

    /// Delete a user identity.
    async fn delete(&self, id: &str) -> Result<(), AuthError>;

    /// Delete all identities for a user.
    async fn delete_by_user_id(&self, user_id: &str) -> Result<i64, AuthError>;
}
