//! Synthetic traffic models.
//!
//! Database models for synthetic traffic configuration and scenarios.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Synthetic scenario template.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SyntheticScenario {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Scenario type: 'success', 'error', 'slow', 'quota'
    pub scenario_type: String,
    /// Configuration JSON
    pub config: serde_json::Value,
    /// System-defined scenarios cannot be deleted
    pub is_system: bool,
    pub created_at: DateTime<Utc>,
}

/// Per-workspace synthetic traffic configuration.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SyntheticTrafficConfig {
    pub id: String,
    pub workspace_id: String,
    pub enabled: bool,
    pub requests_per_minute: i32,
    /// Scenarios JSON array: [{"scenario_id": "...", "weight": 0.5}, ...]
    pub scenarios: serde_json::Value,
    pub route_id: Option<String>,
    pub api_key_id: Option<String>,
    pub is_running: bool,
    pub started_at: Option<DateTime<Utc>>,
    pub stopped_at: Option<DateTime<Utc>>,
    pub requests_sent: i64,
    /// Statistics JSON (can be NULL in DB)
    pub stats: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Changeset for creating/updating synthetic traffic config.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyntheticTrafficConfigChangeset {
    pub enabled: Option<bool>,
    pub requests_per_minute: Option<i32>,
    pub scenarios: Option<serde_json::Value>,
    pub route_id: Option<Option<String>>,
    pub api_key_id: Option<Option<String>>,
    pub is_running: Option<bool>,
    pub started_at: Option<Option<DateTime<Utc>>>,
    pub stopped_at: Option<Option<DateTime<Utc>>>,
    pub requests_sent: Option<i64>,
    pub stats: Option<serde_json::Value>,
}

impl SyntheticTrafficConfigChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn requests_per_minute(mut self, v: i32) -> Self {
        self.requests_per_minute = Some(v);
        self
    }

    pub fn scenarios(mut self, v: serde_json::Value) -> Self {
        self.scenarios = Some(v);
        self
    }

    pub fn route_id(mut self, v: Option<String>) -> Self {
        self.route_id = Some(v);
        self
    }

    pub fn api_key_id(mut self, v: Option<String>) -> Self {
        self.api_key_id = Some(v);
        self
    }

    pub fn is_running(mut self, v: bool) -> Self {
        self.is_running = Some(v);
        self
    }

    pub fn started_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.started_at = Some(v);
        self
    }

    pub fn stopped_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.stopped_at = Some(v);
        self
    }

    pub fn requests_sent(mut self, v: i64) -> Self {
        self.requests_sent = Some(v);
        self
    }

    pub fn stats(mut self, v: serde_json::Value) -> Self {
        self.stats = Some(v);
        self
    }
}
