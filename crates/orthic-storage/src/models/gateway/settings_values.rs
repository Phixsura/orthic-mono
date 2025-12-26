//! SettingsValue entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// SettingsValue entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SettingsValue {
    pub id: String,
    pub key: String,
    pub scope_type: String,
    pub scope_id: Option<String>,
    pub value: String,
    pub set_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// SettingsValue changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsValueChangeset {
    pub key: Option<String>,
    pub scope_type: Option<String>,
    pub scope_id: Option<Option<String>>,
    pub value: Option<String>,
    pub set_by: Option<Option<String>>,
}

impl SettingsValueChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key(mut self, v: impl Into<String>) -> Self {
        self.key = Some(v.into());
        self
    }

    pub fn scope_type(mut self, v: impl Into<String>) -> Self {
        self.scope_type = Some(v.into());
        self
    }

    pub fn scope_id(mut self, v: Option<String>) -> Self {
        self.scope_id = Some(v);
        self
    }

    pub fn value(mut self, v: impl Into<String>) -> Self {
        self.value = Some(v.into());
        self
    }

    pub fn set_by(mut self, v: Option<String>) -> Self {
        self.set_by = Some(v);
        self
    }

}

