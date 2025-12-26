//! UserIdentitie entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// UserIdentitie entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UserIdentitie {
    pub id: String,
    pub user_id: String,
    pub provider_id: String,
    pub subject: String,
    pub email: Option<String>,
    pub raw_profile: Option<serde_json::Value>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// UserIdentitie changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserIdentitieChangeset {
    pub user_id: Option<String>,
    pub provider_id: Option<String>,
    pub subject: Option<String>,
    pub email: Option<Option<String>>,
    pub raw_profile: Option<Option<serde_json::Value>>,
    pub last_login_at: Option<Option<DateTime<Utc>>>,
}

impl UserIdentitieChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
        self
    }

    pub fn subject(mut self, v: impl Into<String>) -> Self {
        self.subject = Some(v.into());
        self
    }

    pub fn email(mut self, v: Option<String>) -> Self {
        self.email = Some(v);
        self
    }

    pub fn raw_profile(mut self, v: Option<serde_json::Value>) -> Self {
        self.raw_profile = Some(v);
        self
    }

    pub fn last_login_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_login_at = Some(v);
        self
    }

}

