//! SocialMergeToken entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// SocialMergeToken entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SocialMergeToken {
    pub id: String,
    pub token_hash: String,
    pub user_id: String,
    pub provider: String,
    pub provider_user_id: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub raw_profile: Option<serde_json::Value>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// SocialMergeToken changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocialMergeTokenChangeset {
    pub token_hash: Option<String>,
    pub user_id: Option<String>,
    pub provider: Option<String>,
    pub provider_user_id: Option<String>,
    pub email: Option<Option<String>>,
    pub display_name: Option<Option<String>>,
    pub avatar_url: Option<Option<String>>,
    pub raw_profile: Option<Option<serde_json::Value>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub used_at: Option<Option<DateTime<Utc>>>,
}

impl SocialMergeTokenChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn token_hash(mut self, v: impl Into<String>) -> Self {
        self.token_hash = Some(v.into());
        self
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn provider(mut self, v: impl Into<String>) -> Self {
        self.provider = Some(v.into());
        self
    }

    pub fn provider_user_id(mut self, v: impl Into<String>) -> Self {
        self.provider_user_id = Some(v.into());
        self
    }

    pub fn email(mut self, v: Option<String>) -> Self {
        self.email = Some(v);
        self
    }

    pub fn display_name(mut self, v: Option<String>) -> Self {
        self.display_name = Some(v);
        self
    }

    pub fn avatar_url(mut self, v: Option<String>) -> Self {
        self.avatar_url = Some(v);
        self
    }

    pub fn raw_profile(mut self, v: Option<serde_json::Value>) -> Self {
        self.raw_profile = Some(v);
        self
    }

    pub fn expires_at(mut self, v: DateTime<Utc>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn used_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.used_at = Some(v);
        self
    }

}

