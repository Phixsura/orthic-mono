//! ChatLog entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Tool usage information for chat logs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolUsage {
    pub name: String,
    pub arguments: Option<serde_json::Value>,
    pub result: Option<serde_json::Value>,
}

/// ChatLog entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ChatLog {
    pub id: i64,
    pub logid: String,

    // Identity information
    pub api_key_id: Option<String>,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,

    // Request information
    pub model: Option<String>,
    pub provider: Option<String>,
    pub provider_id: Option<String>,
    pub route_id: Option<String>,
    pub is_streaming: Option<bool>,

    // Request/Response content
    pub prompt_content: Option<String>,
    pub response_content: Option<String>,

    // Tool usage
    pub tools_used: Option<serde_json::Value>,

    // Fallback information
    pub fallback_used: Option<bool>,
    pub fallback_from_route_id: Option<String>,

    // Token statistics
    pub tokens_in: Option<i32>,
    pub tokens_out: Option<i32>,
    pub tokens_total: Option<i32>,

    // Cost information (in microcents: 1/1000000 of a dollar)
    pub cost_microcents: Option<i64>,

    // Performance information
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,

    // Status
    pub status: String,
    pub status_code: Option<i16>,
    pub error_message: Option<String>,

    // Risk information
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,

    // Custom metadata (X-Orthic-Meta-* headers)
    pub metadata: Option<serde_json::Value>,

    // Trace context
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
    pub parent_span_id: Option<String>,
    pub session_id: Option<String>,
    pub response_id: Option<String>,
    pub previous_response_id: Option<String>,

    // Chain hash for tamper-evident audit trail
    pub chain_hash: Option<String>,
    pub previous_hash: Option<String>,

    // Timestamps
    pub created_at: DateTime<Utc>,
}

/// ChatLog changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatLogChangeset {
    pub logid: Option<String>,

    // Identity information
    pub api_key_id: Option<Option<String>>,
    pub workspace_id: Option<Option<String>>,
    pub organization_id: Option<Option<String>>,

    // Request information
    pub model: Option<Option<String>>,
    pub provider: Option<Option<String>>,
    pub provider_id: Option<Option<String>>,
    pub route_id: Option<Option<String>>,
    pub is_streaming: Option<Option<bool>>,

    // Request/Response content
    pub prompt_content: Option<Option<String>>,
    pub response_content: Option<Option<String>>,

    // Tool usage
    pub tools_used: Option<Option<serde_json::Value>>,

    // Fallback information
    pub fallback_used: Option<Option<bool>>,
    pub fallback_from_route_id: Option<Option<String>>,

    // Token statistics
    pub tokens_in: Option<Option<i32>>,
    pub tokens_out: Option<Option<i32>>,

    // Cost information
    pub cost_microcents: Option<Option<i64>>,

    // Performance information
    pub latency_ms: Option<Option<i32>>,
    pub ttft_ms: Option<Option<i32>>,

    // Status
    pub status: Option<String>,
    pub status_code: Option<Option<i16>>,
    pub error_message: Option<Option<String>>,

    // Risk information
    pub risk_level: Option<Option<String>>,
    pub risk_types: Option<Option<Vec<String>>>,

    // Custom metadata
    pub metadata: Option<Option<serde_json::Value>>,

    // Trace context
    pub trace_id: Option<Option<String>>,
    pub span_id: Option<Option<String>>,
    pub parent_span_id: Option<Option<String>>,
    pub session_id: Option<Option<String>>,
    pub response_id: Option<Option<String>>,
    pub previous_response_id: Option<Option<String>>,

    // Chain hash for tamper-evident audit trail
    pub chain_hash: Option<Option<String>>,
    pub previous_hash: Option<Option<String>>,
}

impl ChatLogChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn logid(mut self, v: impl Into<String>) -> Self {
        self.logid = Some(v.into());
        self
    }

    pub fn api_key_id(mut self, v: Option<String>) -> Self {
        self.api_key_id = Some(v);
        self
    }

    pub fn workspace_id(mut self, v: Option<String>) -> Self {
        self.workspace_id = Some(v);
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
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

    pub fn provider_id(mut self, v: Option<String>) -> Self {
        self.provider_id = Some(v);
        self
    }

    pub fn route_id(mut self, v: Option<String>) -> Self {
        self.route_id = Some(v);
        self
    }

    pub fn is_streaming(mut self, v: Option<bool>) -> Self {
        self.is_streaming = Some(v);
        self
    }

    pub fn prompt_content(mut self, v: Option<String>) -> Self {
        self.prompt_content = Some(v);
        self
    }

    pub fn response_content(mut self, v: Option<String>) -> Self {
        self.response_content = Some(v);
        self
    }

    pub fn tools_used(mut self, v: Option<serde_json::Value>) -> Self {
        self.tools_used = Some(v);
        self
    }

    /// Set tools_used from a vector of ToolUsage.
    pub fn tools_used_from_vec(mut self, tools: Option<Vec<ToolUsage>>) -> Self {
        self.tools_used = Some(tools.and_then(|t| serde_json::to_value(t).ok()));
        self
    }

    pub fn fallback_used(mut self, v: Option<bool>) -> Self {
        self.fallback_used = Some(v);
        self
    }

    pub fn fallback_from_route_id(mut self, v: Option<String>) -> Self {
        self.fallback_from_route_id = Some(v);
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

    pub fn status_code(mut self, v: Option<i16>) -> Self {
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

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    pub fn trace_id(mut self, v: Option<String>) -> Self {
        self.trace_id = Some(v);
        self
    }

    pub fn span_id(mut self, v: Option<String>) -> Self {
        self.span_id = Some(v);
        self
    }

    pub fn parent_span_id(mut self, v: Option<String>) -> Self {
        self.parent_span_id = Some(v);
        self
    }

    pub fn session_id(mut self, v: Option<String>) -> Self {
        self.session_id = Some(v);
        self
    }

    pub fn response_id(mut self, v: Option<String>) -> Self {
        self.response_id = Some(v);
        self
    }

    pub fn previous_response_id(mut self, v: Option<String>) -> Self {
        self.previous_response_id = Some(v);
        self
    }

    pub fn chain_hash(mut self, v: Option<String>) -> Self {
        self.chain_hash = Some(v);
        self
    }

    pub fn previous_hash(mut self, v: Option<String>) -> Self {
        self.previous_hash = Some(v);
        self
    }
}

impl ChatLog {
    /// Parse tools_used as a vector of ToolUsage.
    pub fn parse_tools_used(&self) -> Option<Vec<ToolUsage>> {
        self.tools_used
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    /// Get the _user field from metadata for user attribution.
    pub fn get_metadata_user(&self) -> Option<String> {
        self.metadata
            .as_ref()
            .and_then(|m| m.get("_user"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    /// Get a specific metadata field by key.
    pub fn get_metadata_field(&self, key: &str) -> Option<&serde_json::Value> {
        self.metadata.as_ref().and_then(|m| m.get(key))
    }
}
