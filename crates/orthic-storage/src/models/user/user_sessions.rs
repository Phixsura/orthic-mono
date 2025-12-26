//! UserSession entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// UserSession entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UserSession {
    pub id: String,
    pub user_id: String,
    pub token_hash: String,
    pub token_family: String,
    pub auth_method: String,
    pub organization_id: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub last_active_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// UserSession changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserSessionChangeset {
    pub user_id: Option<String>,
    pub token_hash: Option<String>,
    pub token_family: Option<String>,
    pub auth_method: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub ip_address: Option<Option<String>>,
    pub user_agent: Option<Option<String>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_active_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<Option<DateTime<Utc>>>,
}

impl UserSessionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn token_hash(mut self, v: impl Into<String>) -> Self {
        self.token_hash = Some(v.into());
        self
    }

    pub fn token_family(mut self, v: impl Into<String>) -> Self {
        self.token_family = Some(v.into());
        self
    }

    pub fn auth_method(mut self, v: impl Into<String>) -> Self {
        self.auth_method = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn ip_address(mut self, v: Option<String>) -> Self {
        self.ip_address = Some(v);
        self
    }

    pub fn user_agent(mut self, v: Option<String>) -> Self {
        self.user_agent = Some(v);
        self
    }

    pub fn expires_at(mut self, v: DateTime<Utc>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn last_active_at(mut self, v: DateTime<Utc>) -> Self {
        self.last_active_at = Some(v);
        self
    }

    pub fn revoked_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.revoked_at = Some(v);
        self
    }

}

