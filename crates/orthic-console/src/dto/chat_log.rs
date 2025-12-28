//! Chat log DTOs for API layer.
//!
//! Note: Response format is aligned with airlock-gateway for consistency.

use crate::service::{ChatLogInfo, ChatLogStatsInfo};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Query parameters for listing chat logs.
/// Uses limit/offset to match airlock-gateway pagination style.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListChatLogsParams {
    pub api_key_id: Option<String>,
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
}

/// Query parameters for chat log stats.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatLogStatsParams {
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub group_by: Option<String>,
}

/// Chat log response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatLogResponse {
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
    /// Cost in USD (converted from microcents).
    pub cost_usd: Option<f64>,
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,
    pub status: String,
    pub status_code: Option<i16>,
    pub error_message: Option<String>,
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
}

/// Pagination info (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationResponse {
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

/// Paginated chat logs response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListChatLogsResponse {
    pub data: Vec<ChatLogResponse>,
    pub pagination: PaginationResponse,
}

/// Stats entry (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
pub struct PeriodResponse {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// Stats list response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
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
        Self {
            request_id: info.request_id,
            api_key_id: info.api_key_id,
            organization_id: info.organization_id,
            team_id: info.team_id,
            model: info.model,
            provider: info.provider,
            endpoint_id: info.endpoint_id,
            is_streaming: info.is_streaming,
            tokens_in: info.tokens_in,
            tokens_out: info.tokens_out,
            tokens_total: info.tokens_total,
            cost_usd: info.cost_microcents.map(microcents_to_usd),
            latency_ms: info.latency_ms,
            ttft_ms: info.ttft_ms,
            status: info.status,
            status_code: info.status_code.map(|c| c as i16),
            error_message: info.error_message,
            risk_level: info.risk_level,
            risk_types: info.risk_types,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_chat_logs_params_deserialize() {
        let json = r#"{"apiKeyId":"ak_test","limit":20,"offset":0}"#;
        let params: ListChatLogsParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.api_key_id, Some("ak_test".to_string()));
        assert_eq!(params.limit, Some(20));
        assert_eq!(params.offset, Some(0));
    }

    #[test]
    fn test_chat_log_stats_params_deserialize() {
        let json = r#"{"groupBy":"model"}"#;
        let params: ChatLogStatsParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.group_by, Some("model".to_string()));
    }

    #[test]
    fn test_microcents_to_usd() {
        assert!((microcents_to_usd(100_000_000) - 1.0).abs() < 0.0001);
        assert!((microcents_to_usd(50_000_000) - 0.5).abs() < 0.0001);
    }
}
