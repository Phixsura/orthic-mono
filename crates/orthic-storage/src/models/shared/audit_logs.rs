//! AuditLog entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// AuditLog entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: i64,
    pub actor_id: String,
    pub actor_type: String,
    pub actor_ip: Option<String>,
    pub organization_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub details: Option<serde_json::Value>,
    pub request_id: Option<String>,
    pub user_agent: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// AuditLog changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditLogChangeset {
    pub actor_id: Option<String>,
    pub actor_type: Option<String>,
    pub actor_ip: Option<Option<String>>,
    pub organization_id: Option<Option<String>>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<Option<String>>,
    pub details: Option<Option<serde_json::Value>>,
    pub request_id: Option<Option<String>>,
    pub user_agent: Option<Option<String>>,
    pub status: Option<String>,
    pub error_message: Option<Option<String>>,
}

impl AuditLogChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn actor_id(mut self, v: impl Into<String>) -> Self {
        self.actor_id = Some(v.into());
        self
    }

    pub fn actor_type(mut self, v: impl Into<String>) -> Self {
        self.actor_type = Some(v.into());
        self
    }

    pub fn actor_ip(mut self, v: Option<String>) -> Self {
        self.actor_ip = Some(v);
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn action(mut self, v: impl Into<String>) -> Self {
        self.action = Some(v.into());
        self
    }

    pub fn resource_type(mut self, v: impl Into<String>) -> Self {
        self.resource_type = Some(v.into());
        self
    }

    pub fn resource_id(mut self, v: Option<String>) -> Self {
        self.resource_id = Some(v);
        self
    }

    pub fn details(mut self, v: Option<serde_json::Value>) -> Self {
        self.details = Some(v);
        self
    }

    pub fn request_id(mut self, v: Option<String>) -> Self {
        self.request_id = Some(v);
        self
    }

    pub fn user_agent(mut self, v: Option<String>) -> Self {
        self.user_agent = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn error_message(mut self, v: Option<String>) -> Self {
        self.error_message = Some(v);
        self
    }

}

