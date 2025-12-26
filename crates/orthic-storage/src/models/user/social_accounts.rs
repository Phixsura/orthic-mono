//! SocialAccount entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// SocialAccount entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SocialAccount {
    pub id: String,
    pub user_id: String,
    pub provider: String,
    pub provider_user_id: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub token_expires_at: Option<DateTime<Utc>>,
    pub raw_profile: Option<serde_json::Value>,
    pub wechat_union_id: Option<String>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// SocialAccount changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocialAccountChangeset {
    pub user_id: Option<String>,
    pub provider: Option<String>,
    pub provider_user_id: Option<String>,
    pub email: Option<Option<String>>,
    pub display_name: Option<Option<String>>,
    pub avatar_url: Option<Option<String>>,
    pub access_token: Option<Option<String>>,
    pub refresh_token: Option<Option<String>>,
    pub token_expires_at: Option<Option<DateTime<Utc>>>,
    pub raw_profile: Option<Option<serde_json::Value>>,
    pub wechat_union_id: Option<Option<String>>,
    pub last_login_at: Option<Option<DateTime<Utc>>>,
}

impl SocialAccountChangeset {
    pub fn new() -> Self {
        Self::default()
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

    pub fn access_token(mut self, v: Option<String>) -> Self {
        self.access_token = Some(v);
        self
    }

    pub fn refresh_token(mut self, v: Option<String>) -> Self {
        self.refresh_token = Some(v);
        self
    }

    pub fn token_expires_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.token_expires_at = Some(v);
        self
    }

    pub fn raw_profile(mut self, v: Option<serde_json::Value>) -> Self {
        self.raw_profile = Some(v);
        self
    }

    pub fn wechat_union_id(mut self, v: Option<String>) -> Self {
        self.wechat_union_id = Some(v);
        self
    }

    pub fn last_login_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_login_at = Some(v);
        self
    }

}

