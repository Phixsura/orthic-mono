//! Provider Model entity and changeset.
//!
//! Represents models discovered from a provider, stored persistently
//! for efficient access without repeatedly calling provider APIs.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ProviderModel entity - represents a model discovered from a provider.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ProviderModel {
    pub id: String,
    pub provider_id: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub owned_by: Option<String>,
    pub enabled: bool,
    pub capabilities: Option<serde_json::Value>,
    pub context_length: Option<i32>,
    pub metadata: Option<serde_json::Value>,
    pub discovered_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ProviderModel changeset for create/update operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderModelChangeset {
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub display_name: Option<Option<String>>,
    pub owned_by: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub capabilities: Option<Option<serde_json::Value>>,
    pub context_length: Option<Option<i32>>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl ProviderModelChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
        self
    }

    pub fn model_id(mut self, v: impl Into<String>) -> Self {
        self.model_id = Some(v.into());
        self
    }

    pub fn display_name(mut self, v: Option<String>) -> Self {
        self.display_name = Some(v);
        self
    }

    pub fn owned_by(mut self, v: Option<String>) -> Self {
        self.owned_by = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn capabilities(mut self, v: Option<serde_json::Value>) -> Self {
        self.capabilities = Some(v);
        self
    }

    pub fn context_length(mut self, v: Option<i32>) -> Self {
        self.context_length = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }
}
