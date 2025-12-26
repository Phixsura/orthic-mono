//! UserPassword entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// UserPassword entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UserPassword {
    pub user_id: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// UserPassword changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserPasswordChangeset {
    pub user_id: Option<String>,
    pub password_hash: Option<String>,
}

impl UserPasswordChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn password_hash(mut self, v: impl Into<String>) -> Self {
        self.password_hash = Some(v.into());
        self
    }

}

