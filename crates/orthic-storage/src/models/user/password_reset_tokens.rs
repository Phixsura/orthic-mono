//! PasswordResetToken entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// PasswordResetToken entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PasswordResetToken {
    pub id: String,
    pub user_id: String,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// PasswordResetToken changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PasswordResetTokenChangeset {
    pub user_id: Option<String>,
    pub token_hash: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub used_at: Option<Option<DateTime<Utc>>>,
}

impl PasswordResetTokenChangeset {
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

    pub fn expires_at(mut self, v: DateTime<Utc>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn used_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.used_at = Some(v);
        self
    }

}

