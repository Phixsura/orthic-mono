//! Chat log DTOs for API layer.
//!
//! Note: Response format is aligned with orthic-gateway for consistency.

use crate::service::{ChatLogInfo, ChatLogStatsInfo, SessionDetailInfo, SessionInfo};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Query parameters for listing chat logs.
/// Uses limit/offset to match orthic-gateway pagination style.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListChatLogsParams {
    pub logid: Option<String>,
    pub api_key_id: Option<String>,
    pub workspace_id: Option<String>,
    pub route_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub status: Option<String>,
    pub risk_level: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub min_tokens: Option<i32>,
    pub max_tokens: Option<i32>,
    /// Limit for pagination (default 20, max 100).
    pub limit: Option<i64>,
    /// Offset for pagination (default 0).
    pub offset: Option<i64>,
    pub order: Option<String>,
    pub trace_id: Option<String>,
    pub session_id: Option<String>,
}

/// Query parameters for chat log stats.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatLogStatsParams {
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub group_by: Option<String>,
}

/// Schema-only type for handler timing entries (used by utoipa, not serialized).
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg(feature = "openapi")]
pub struct HandlerTimingEntry {
    pub phase: String,
    pub step: String,
    pub handler: String,
    pub duration_us: i64,
    pub status: String,
    pub parallel: bool,
}

/// Schema-only type for lifecycle timing (used by utoipa, not serialized).
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg(feature = "openapi")]
pub struct LifecycleTimingEntry {
    pub pipeline_ms: i64,
    pub provider_request_ms: i64,
    pub post_response_ms: i64,
}

/// Schema-only type for retry attempt entries (used by utoipa, not serialized).
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg(feature = "openapi")]
pub struct RetryAttemptEntry {
    pub attempt: i32,
    pub duration_ms: i64,
    pub status: String,
}

/// Tool usage information in response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ToolUsageResponse {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
}

/// Chat log response (matches orthic-gateway format).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ChatLogResponse {
    pub logid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_streaming: Option<bool>,
    // Request/Response content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_content: Option<String>,
    // Tool usage
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools_used: Option<Vec<ToolUsageResponse>>,
    // Fallback information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_used: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_from_route_id: Option<String>,
    // Token statistics
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_in: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_out: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_total: Option<i32>,
    /// Cost in USD (converted from microcents).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttft_ms: Option<i32>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_code: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_types: Option<Vec<String>>,
    /// Pipeline phase timing breakdown (e.g. pre_request_ms, pre_forward_ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<std::collections::HashMap<String, i64>>))]
    pub pipeline_timing: Option<serde_json::Value>,
    /// Per-handler timing breakdown (phase, step, handler, duration_us, status, parallel).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Vec<HandlerTimingEntry>>))]
    pub handler_timings: Option<serde_json::Value>,
    /// Lifecycle timing (pipeline_ms, provider_request_ms, post_response_ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<LifecycleTimingEntry>))]
    pub lifecycle_timing: Option<serde_json::Value>,
    /// Retry attempts with per-attempt timing and status.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Vec<RetryAttemptEntry>>))]
    pub retry_attempts: Option<serde_json::Value>,
    /// Trace ID for distributed tracing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    /// Span ID for this request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span_id: Option<String>,
    /// Session ID for multi-request grouping.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Response ID for chaining (Responses API).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_id: Option<String>,
    /// Previous response ID for building call chains.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Pagination info (matches orthic-gateway format).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct PaginationResponse {
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

/// Paginated chat logs response (matches orthic-gateway format).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ListChatLogsResponse {
    pub data: Vec<ChatLogResponse>,
    pub pagination: PaginationResponse,
}

/// Stats entry (matches orthic-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatLogStatsEntry {
    pub group_value: Option<String>,
    pub request_count: i64,
    pub success_count: i64,
    pub error_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    /// Total cost in USD.
    pub total_cost_usd: f64,
    pub avg_latency_ms: Option<f64>,
    pub p95_latency_ms: Option<i32>,
}

/// Period for stats.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PeriodResponse {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// Stats list response (matches orthic-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatLogsStatsResponse {
    pub data: Vec<ChatLogStatsEntry>,
    pub period: PeriodResponse,
}

/// Convert microcents to USD.
fn microcents_to_usd(microcents: i64) -> f64 {
    microcents as f64 / 100_000_000.0
}

impl From<ChatLogInfo> for ChatLogResponse {
    fn from(info: ChatLogInfo) -> Self {
        // Convert ToolUsageInfo to ToolUsageResponse
        let tools_used = info.tools_used.map(|tools| {
            tools
                .into_iter()
                .map(|t| ToolUsageResponse {
                    name: t.name,
                    arguments: t.arguments,
                    result: t.result,
                })
                .collect()
        });

        Self {
            logid: info.logid,
            api_key_id: info.api_key_id,
            workspace_id: info.workspace_id,
            organization_id: info.organization_id,
            model: info.model,
            provider: info.provider,
            provider_id: info.provider_id,
            route_id: info.route_id,
            is_streaming: info.is_streaming,
            prompt_content: info.prompt_content,
            response_content: info.response_content,
            tools_used,
            fallback_used: info.fallback_used,
            fallback_from_route_id: info.fallback_from_route_id,
            tokens_in: info.tokens_in,
            tokens_out: info.tokens_out,
            tokens_total: info.tokens_total,
            cost_usd: info.cost_microcents.map(microcents_to_usd),
            latency_ms: info.latency_ms,
            ttft_ms: info.ttft_ms,
            status: info.status,
            status_code: info.status_code,
            error_message: info.error_message,
            risk_level: info.risk_level,
            risk_types: info.risk_types,
            pipeline_timing: info.pipeline_timing,
            handler_timings: info.handler_timings,
            lifecycle_timing: info.lifecycle_timing,
            retry_attempts: info.retry_attempts,
            trace_id: info.trace_id,
            span_id: info.span_id,
            session_id: info.session_id,
            response_id: info.response_id,
            previous_response_id: info.previous_response_id,
            created_at: info.created_at,
        }
    }
}

impl From<ChatLogStatsInfo> for ChatLogStatsEntry {
    fn from(stats: ChatLogStatsInfo) -> Self {
        Self {
            group_value: stats.group_value,
            request_count: stats.request_count,
            success_count: stats.success_count,
            error_count: stats.error_count,
            total_tokens_in: stats.total_tokens_in,
            total_tokens_out: stats.total_tokens_out,
            total_cost_usd: microcents_to_usd(stats.total_cost_microcents),
            avg_latency_ms: stats.avg_latency_ms,
            p95_latency_ms: stats.p95_latency_ms,
        }
    }
}

/// Query parameters for listing sessions.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListSessionsParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Session summary response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct SessionResponse {
    pub session_id: String,
    pub request_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    pub total_cost_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_latency_ms: Option<f64>,
    pub success_count: i64,
    pub error_count: i64,
    pub models: Vec<String>,
    pub first_request_at: DateTime<Utc>,
    pub last_request_at: DateTime<Utc>,
}

/// Paginated sessions list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ListSessionsResponse {
    pub data: Vec<SessionResponse>,
    pub pagination: PaginationResponse,
}

/// Session detail response with all requests.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct SessionDetailResponse {
    pub session_id: String,
    pub request_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    pub total_cost_usd: f64,
    pub success_count: i64,
    pub error_count: i64,
    pub requests: Vec<ChatLogResponse>,
}

impl From<SessionInfo> for SessionResponse {
    fn from(s: SessionInfo) -> Self {
        Self {
            session_id: s.session_id,
            request_count: s.request_count,
            total_tokens_in: s.total_tokens_in,
            total_tokens_out: s.total_tokens_out,
            total_cost_usd: microcents_to_usd(s.total_cost_microcents),
            avg_latency_ms: s.avg_latency_ms,
            success_count: s.success_count,
            error_count: s.error_count,
            models: s.models,
            first_request_at: s.first_request_at,
            last_request_at: s.last_request_at,
        }
    }
}

impl From<SessionDetailInfo> for SessionDetailResponse {
    fn from(d: SessionDetailInfo) -> Self {
        Self {
            session_id: d.session_id,
            request_count: d.request_count,
            total_tokens_in: d.total_tokens_in,
            total_tokens_out: d.total_tokens_out,
            total_cost_usd: microcents_to_usd(d.total_cost_microcents),
            success_count: d.success_count,
            error_count: d.error_count,
            requests: d.requests.into_iter().map(ChatLogResponse::from).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_chat_logs_params_deserialize() {
        let json = r#"{"api_key_id":"ak_test","limit":20,"offset":0}"#;
        let params: ListChatLogsParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.api_key_id, Some("ak_test".to_string()));
        assert_eq!(params.limit, Some(20));
        assert_eq!(params.offset, Some(0));
    }

    #[test]
    fn test_chat_log_stats_params_deserialize() {
        let json = r#"{"group_by":"model"}"#;
        let params: ChatLogStatsParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.group_by, Some("model".to_string()));
    }

    #[test]
    fn test_microcents_to_usd() {
        assert!((microcents_to_usd(100_000_000) - 1.0).abs() < 0.0001);
        assert!((microcents_to_usd(50_000_000) - 0.5).abs() < 0.0001);
    }
}
