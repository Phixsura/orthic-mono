//! AuthAuditLog entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// AuthAuditLog entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AuthAuditLog {
    pub id: String,
    pub event_type: String,
    pub user_id: Option<String>,
    pub organization_id: Option<String>,
    pub details: Option<serde_json::Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// AuthAuditLog changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuthAuditLogChangeset {
    pub event_type: Option<String>,
    pub user_id: Option<Option<String>>,
    pub organization_id: Option<Option<String>>,
    pub details: Option<Option<serde_json::Value>>,
    pub ip_address: Option<Option<String>>,
    pub user_agent: Option<Option<String>>,
}

impl AuthAuditLogChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn event_type(mut self, v: impl Into<String>) -> Self {
        self.event_type = Some(v.into());
        self
    }

    pub fn user_id(mut self, v: Option<String>) -> Self {
        self.user_id = Some(v);
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn details(mut self, v: Option<serde_json::Value>) -> Self {
        self.details = Some(v);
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

}

