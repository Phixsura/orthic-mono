//! AlertRule entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Alert rule entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AlertRule {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub metric: String,
    pub condition: String,
    pub threshold: f64,
    pub period: String,
    pub webhook_url: Option<String>,
    pub channels: Vec<String>,
    pub enabled: bool,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Alert rule changeset for updates.
///
/// Does not include workspace_id or organization_id as these are
/// immutable fields set at creation time.
#[derive(Debug, Clone, Default)]
pub struct AlertRuleChangeset {
    pub name: Option<String>,
    pub metric: Option<String>,
    pub condition: Option<String>,
    pub threshold: Option<f64>,
    pub period: Option<String>,
    pub webhook_url: Option<Option<String>>,
    pub channels: Option<Vec<String>>,
    pub enabled: Option<bool>,
}

impl AlertRuleChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn metric(mut self, v: impl Into<String>) -> Self {
        self.metric = Some(v.into());
        self
    }

    pub fn condition(mut self, v: impl Into<String>) -> Self {
        self.condition = Some(v.into());
        self
    }

    pub fn threshold(mut self, v: f64) -> Self {
        self.threshold = Some(v);
        self
    }

    pub fn period(mut self, v: impl Into<String>) -> Self {
        self.period = Some(v.into());
        self
    }

    pub fn webhook_url(mut self, v: Option<String>) -> Self {
        self.webhook_url = Some(v);
        self
    }

    pub fn channels(mut self, v: Vec<String>) -> Self {
        self.channels = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }
}
