//! Audit event types.

use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// Event type.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    Request,
    Response,
    AuthSuccess,
    AuthFailure,
    RateLimited,
    QuotaExceeded,
    ContentBlocked,
    Error,
}

/// Tool usage information captured during request/response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolUsageEvent {
    pub name: String,
    pub arguments: Option<serde_json::Value>,
    pub result: Option<serde_json::Value>,
}

/// Audit event.
#[derive(Debug, Clone, Serialize)]
pub struct AuditEvent {
    pub timestamp: SystemTime,
    pub event_type: EventType,
    pub logid: String,

    // Identity information
    pub tenant_id: Option<String>,
    pub user_id: Option<String>,
    pub api_key_id: Option<String>,
    pub organization_id: Option<String>,
    pub workspace_id: Option<String>,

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
    pub tools_used: Option<Vec<ToolUsageEvent>>,

    // Fallback information
    pub fallback_used: Option<bool>,
    pub fallback_from_route_id: Option<String>,

    // Token statistics
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,

    // Cost information (in microcents: 1/1000000 of a dollar)
    pub cost_microcents: Option<i64>,

    // Performance information
    pub latency_ms: Option<u64>,
    pub ttft_ms: Option<u32>,

    // Status
    pub status_code: Option<u16>,
    pub error: Option<String>,

    // Risk information
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,

    // Custom metadata (from X-Orthic-Meta-* headers)
    pub metadata: Option<serde_json::Value>,

    // Trace context
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
    pub parent_span_id: Option<String>,
    pub session_id: Option<String>,
    pub response_id: Option<String>,
    pub previous_response_id: Option<String>,

    // Tool loop metrics
    pub tool_iterations: Option<u32>,
    pub tool_calls_count: Option<u32>,
    pub tool_errors_count: Option<u32>,
    pub tool_latency_ms: Option<u64>,
}

impl AuditEvent {
    pub fn new(event_type: EventType, logid: String) -> Self {
        Self {
            timestamp: SystemTime::now(),
            event_type,
            logid,
            tenant_id: None,
            user_id: None,
            api_key_id: None,
            organization_id: None,
            workspace_id: None,
            model: None,
            provider: None,
            provider_id: None,
            route_id: None,
            is_streaming: None,
            prompt_content: None,
            response_content: None,
            tools_used: None,
            fallback_used: None,
            fallback_from_route_id: None,
            tokens_in: None,
            tokens_out: None,
            cost_microcents: None,
            latency_ms: None,
            ttft_ms: None,
            status_code: None,
            error: None,
            risk_level: None,
            risk_types: None,
            metadata: None,
            trace_id: None,
            span_id: None,
            parent_span_id: None,
            session_id: None,
            response_id: None,
            previous_response_id: None,
            tool_iterations: None,
            tool_calls_count: None,
            tool_errors_count: None,
            tool_latency_ms: None,
        }
    }

    /// Create a new audit event with a specific logid.
    pub fn with_logid(event_type: EventType, logid: String) -> Self {
        Self::new(event_type, logid)
    }

    /// Set the prompt content.
    pub fn set_prompt(&mut self, content: String) {
        self.prompt_content = Some(content);
    }

    /// Set the response content.
    pub fn set_response(&mut self, content: String) {
        self.response_content = Some(content);
    }

    /// Set tools used during the request.
    pub fn set_tools(&mut self, tools: Vec<ToolUsageEvent>) {
        if !tools.is_empty() {
            self.tools_used = Some(tools);
        }
    }

    /// Set fallback information.
    pub fn set_fallback(&mut self, from_route_id: String) {
        self.fallback_used = Some(true);
        self.fallback_from_route_id = Some(from_route_id);
    }

    /// Set risk information.
    pub fn set_risk(&mut self, level: String, types: Vec<String>) {
        self.risk_level = Some(level);
        if !types.is_empty() {
            self.risk_types = Some(types);
        }
    }

    /// Set custom metadata from X-Orthic-Meta-* headers.
    pub fn set_metadata(&mut self, metadata: serde_json::Value) {
        self.metadata = Some(metadata);
    }

    /// Strip verbose detail for sampled-down events.
    ///
    /// Removes handler timings, prompt/response content, and tool details
    /// while keeping essential metadata (lifecycle timing, trace context, tokens, cost).
    pub fn strip_detail(&mut self) {
        self.prompt_content = None;
        self.response_content = None;
        self.tools_used = None;

        // Remove verbose metadata keys but keep lifecycle summary
        if let Some(ref mut meta) = self.metadata {
            if let Some(obj) = meta.as_object_mut() {
                obj.remove("_handler_timings");
                obj.remove("_retry_attempts");
            }
        }
    }
}
