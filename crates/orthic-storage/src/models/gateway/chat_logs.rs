//! ChatLog entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ChatLog entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ChatLog {
    pub id: i64,
    pub request_id: String,
    pub api_key_id: Option<String>,
    pub organization_id: Option<String>,
    pub team_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub endpoint_id: Option<String>,
    pub is_streaming: Option<bool>,
    pub tokens_in: Option<i32>,
    pub tokens_out: Option<i32>,
    pub tokens_total: Option<i32>,
    pub cost_microcents: Option<i64>,
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,
    pub status: String,
    pub status_code: Option<i32>,
    pub error_message: Option<String>,
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
}

/// ChatLog changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatLogChangeset {
    pub request_id: Option<String>,
    pub api_key_id: Option<Option<String>>,
    pub organization_id: Option<Option<String>>,
    pub team_id: Option<Option<String>>,
    pub model: Option<Option<String>>,
    pub provider: Option<Option<String>>,
    pub endpoint_id: Option<Option<String>>,
    pub is_streaming: Option<Option<bool>>,
    pub tokens_in: Option<Option<i32>>,
    pub tokens_out: Option<Option<i32>>,
    pub tokens_total: Option<Option<i32>>,
    pub cost_microcents: Option<Option<i64>>,
    pub latency_ms: Option<Option<i32>>,
    pub ttft_ms: Option<Option<i32>>,
    pub status: Option<String>,
    pub status_code: Option<Option<i32>>,
    pub error_message: Option<Option<String>>,
    pub risk_level: Option<Option<String>>,
    pub risk_types: Option<Option<Vec<String>>>,
}

impl ChatLogChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request_id(mut self, v: impl Into<String>) -> Self {
        self.request_id = Some(v.into());
        self
    }

    pub fn api_key_id(mut self, v: Option<String>) -> Self {
        self.api_key_id = Some(v);
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn team_id(mut self, v: Option<String>) -> Self {
        self.team_id = Some(v);
        self
    }

    pub fn model(mut self, v: Option<String>) -> Self {
        self.model = Some(v);
        self
    }

    pub fn provider(mut self, v: Option<String>) -> Self {
        self.provider = Some(v);
        self
    }

    pub fn endpoint_id(mut self, v: Option<String>) -> Self {
        self.endpoint_id = Some(v);
        self
    }

    pub fn is_streaming(mut self, v: Option<bool>) -> Self {
        self.is_streaming = Some(v);
        self
    }

    pub fn tokens_in(mut self, v: Option<i32>) -> Self {
        self.tokens_in = Some(v);
        self
    }

    pub fn tokens_out(mut self, v: Option<i32>) -> Self {
        self.tokens_out = Some(v);
        self
    }

    pub fn tokens_total(mut self, v: Option<i32>) -> Self {
        self.tokens_total = Some(v);
        self
    }

    pub fn cost_microcents(mut self, v: Option<i64>) -> Self {
        self.cost_microcents = Some(v);
        self
    }

    pub fn latency_ms(mut self, v: Option<i32>) -> Self {
        self.latency_ms = Some(v);
        self
    }

    pub fn ttft_ms(mut self, v: Option<i32>) -> Self {
        self.ttft_ms = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn status_code(mut self, v: Option<i32>) -> Self {
        self.status_code = Some(v);
        self
    }

    pub fn error_message(mut self, v: Option<String>) -> Self {
        self.error_message = Some(v);
        self
    }

    pub fn risk_level(mut self, v: Option<String>) -> Self {
        self.risk_level = Some(v);
        self
    }

    pub fn risk_types(mut self, v: Option<Vec<String>>) -> Self {
        self.risk_types = Some(v);
        self
    }

}

