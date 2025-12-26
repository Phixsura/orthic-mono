//! SettingsAuditLog entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// SettingsAuditLog entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SettingsAuditLog {
    pub id: i64,
    pub setting_id: String,
    pub key: String,
    pub scope_type: String,
    pub scope_id: Option<String>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub changed_by: String,
    pub change_reason: Option<String>,
    pub ip_address: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// SettingsAuditLog changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsAuditLogChangeset {
    pub setting_id: Option<String>,
    pub key: Option<String>,
    pub scope_type: Option<String>,
    pub scope_id: Option<Option<String>>,
    pub old_value: Option<Option<String>>,
    pub new_value: Option<Option<String>>,
    pub changed_by: Option<String>,
    pub change_reason: Option<Option<String>>,
    pub ip_address: Option<Option<String>>,
}

impl SettingsAuditLogChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn setting_id(mut self, v: impl Into<String>) -> Self {
        self.setting_id = Some(v.into());
        self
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

    pub fn old_value(mut self, v: Option<String>) -> Self {
        self.old_value = Some(v);
        self
    }

    pub fn new_value(mut self, v: Option<String>) -> Self {
        self.new_value = Some(v);
        self
    }

    pub fn changed_by(mut self, v: impl Into<String>) -> Self {
        self.changed_by = Some(v.into());
        self
    }

    pub fn change_reason(mut self, v: Option<String>) -> Self {
        self.change_reason = Some(v);
        self
    }

    pub fn ip_address(mut self, v: Option<String>) -> Self {
        self.ip_address = Some(v);
        self
    }

}

