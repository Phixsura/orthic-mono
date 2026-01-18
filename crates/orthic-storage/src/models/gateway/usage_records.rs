//! UsageRecord entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// UsageRecord entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UsageRecord {
    pub id: i64,
    pub api_key_id: String,
    pub route_id: String,
    pub provider_id: String,
    pub workspace_id: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub total_tokens: i32,
    /// Tokens served from provider cache (Anthropic style, 10% cost)
    pub cached_input_tokens: Option<i32>,
    /// Tokens written to provider cache (Anthropic style, 125% cost)
    pub cache_write_tokens: Option<i32>,
    /// Response served from our gateway cache (0 cost)
    pub cache_hit: Option<bool>,
    pub latency_ms: Option<i32>,
    pub status: String,
    pub error_code: Option<String>,
    pub provider_cost: Option<i64>,
    pub service_fee: Option<i64>,
    pub total_cost: Option<i64>,
    pub is_byok: Option<bool>,
    pub is_synthetic: Option<bool>,
    pub created_at: DateTime<Utc>,
}

/// UsageRecord changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageRecordChangeset {
    pub api_key_id: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub workspace_id: Option<String>,
    pub model: Option<String>,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub total_tokens: Option<i32>,
    /// Tokens served from provider cache (Anthropic style)
    pub cached_input_tokens: Option<Option<i32>>,
    /// Tokens written to provider cache (Anthropic style)
    pub cache_write_tokens: Option<Option<i32>>,
    /// Response served from our gateway cache
    pub cache_hit: Option<Option<bool>>,
    pub latency_ms: Option<Option<i32>>,
    pub status: Option<String>,
    pub error_code: Option<Option<String>>,
    pub provider_cost: Option<Option<i64>>,
    pub service_fee: Option<Option<i64>>,
    pub total_cost: Option<Option<i64>>,
    pub is_byok: Option<Option<bool>>,
    pub is_synthetic: Option<Option<bool>>,
}

impl UsageRecordChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn api_key_id(mut self, v: impl Into<String>) -> Self {
        self.api_key_id = Some(v.into());
        self
    }

    pub fn route_id(mut self, v: impl Into<String>) -> Self {
        self.route_id = Some(v.into());
        self
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
        self
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn input_tokens(mut self, v: i32) -> Self {
        self.input_tokens = Some(v);
        self
    }

    pub fn output_tokens(mut self, v: i32) -> Self {
        self.output_tokens = Some(v);
        self
    }

    pub fn total_tokens(mut self, v: i32) -> Self {
        self.total_tokens = Some(v);
        self
    }

    pub fn cached_input_tokens(mut self, v: Option<i32>) -> Self {
        self.cached_input_tokens = Some(v);
        self
    }

    pub fn cache_write_tokens(mut self, v: Option<i32>) -> Self {
        self.cache_write_tokens = Some(v);
        self
    }

    pub fn cache_hit(mut self, v: Option<bool>) -> Self {
        self.cache_hit = Some(v);
        self
    }

    pub fn latency_ms(mut self, v: Option<i32>) -> Self {
        self.latency_ms = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn error_code(mut self, v: Option<String>) -> Self {
        self.error_code = Some(v);
        self
    }

    pub fn provider_cost(mut self, v: Option<i64>) -> Self {
        self.provider_cost = Some(v);
        self
    }

    pub fn service_fee(mut self, v: Option<i64>) -> Self {
        self.service_fee = Some(v);
        self
    }

    pub fn total_cost(mut self, v: Option<i64>) -> Self {
        self.total_cost = Some(v);
        self
    }

    pub fn is_byok(mut self, v: Option<bool>) -> Self {
        self.is_byok = Some(v);
        self
    }

    pub fn is_synthetic(mut self, v: Option<bool>) -> Self {
        self.is_synthetic = Some(v);
        self
    }
}
