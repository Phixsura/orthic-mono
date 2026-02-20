//! Webhook entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Webhook entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Webhook {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    pub headers: Option<serde_json::Value>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_failure_at: Option<DateTime<Utc>>,
    pub failure_count: i32,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Webhook changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebhookChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub url: Option<String>,
    pub secret: Option<Option<String>>,
    pub events: Option<Vec<String>>,
    pub enabled: Option<bool>,
    pub retry_count: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub headers: Option<Option<serde_json::Value>>,
    pub last_triggered_at: Option<Option<DateTime<Utc>>>,
    pub last_success_at: Option<Option<DateTime<Utc>>>,
    pub last_failure_at: Option<Option<DateTime<Utc>>>,
    pub failure_count: Option<i32>,
    pub creator_id: Option<String>,
}

impl WebhookChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn url(mut self, v: impl Into<String>) -> Self {
        self.url = Some(v.into());
        self
    }

    pub fn secret(mut self, v: Option<String>) -> Self {
        self.secret = Some(v);
        self
    }

    pub fn events(mut self, v: Vec<String>) -> Self {
        self.events = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn retry_count(mut self, v: i32) -> Self {
        self.retry_count = Some(v);
        self
    }

    pub fn timeout_seconds(mut self, v: i32) -> Self {
        self.timeout_seconds = Some(v);
        self
    }

    pub fn headers(mut self, v: Option<serde_json::Value>) -> Self {
        self.headers = Some(v);
        self
    }

    pub fn last_triggered_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_triggered_at = Some(v);
        self
    }

    pub fn last_success_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_success_at = Some(v);
        self
    }

    pub fn last_failure_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_failure_at = Some(v);
        self
    }

    pub fn failure_count(mut self, v: i32) -> Self {
        self.failure_count = Some(v);
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }
}
