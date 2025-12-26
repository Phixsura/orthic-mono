//! MfaRecoveryCode entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// MfaRecoveryCode entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct MfaRecoveryCode {
    pub id: String,
    pub user_id: String,
    pub code_hash: String,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// MfaRecoveryCode changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MfaRecoveryCodeChangeset {
    pub user_id: Option<String>,
    pub code_hash: Option<String>,
    pub used_at: Option<Option<DateTime<Utc>>>,
}

impl MfaRecoveryCodeChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn code_hash(mut self, v: impl Into<String>) -> Self {
        self.code_hash = Some(v.into());
        self
    }

    pub fn used_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.used_at = Some(v);
        self
    }

}

