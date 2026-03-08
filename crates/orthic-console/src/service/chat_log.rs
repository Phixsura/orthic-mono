//! Chat logs service for orthic-console.
//!
//! Provides business logic for querying LLM chat logs including:
//! - List with filtering and pagination
//! - Get single log by logid
//! - Statistics with grouping
//! - Team-scoped queries with access control

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use orthic_storage::{
    ChatLog, ChatLogQuery, ChatLogStats, ChatLogStore, SessionSummary, StatsGroupBy, Store,
};
use orthic_telemetry::{debug_, warn_};
use serde::Deserialize;

/// Chat log service.
#[derive(Clone)]
pub struct ChatLogService {
    store: ChatLogStore,
}

/// Query parameters for listing chat logs.
/// Uses limit/offset pagination to match orthic-gateway.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListChatLogsQuery {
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
pub struct ChatLogStatsQuery {
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub group_by: Option<String>,
}

/// Tool usage information for chat logs.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolUsageInfo {
    pub name: String,
    pub arguments: Option<serde_json::Value>,
    pub result: Option<serde_json::Value>,
}

/// Chat log info for service layer.
/// Cost is stored as microcents, DTO layer converts to USD.
#[derive(Debug, Clone)]
pub struct ChatLogInfo {
    pub logid: String,
    pub api_key_id: Option<String>,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub provider_id: Option<String>,
    pub route_id: Option<String>,
    pub is_streaming: Option<bool>,
    // Request/Response content
    pub prompt_content: Option<String>,
    pub response_content: Option<String>,
    // Tool usage
    pub tools_used: Option<Vec<ToolUsageInfo>>,
    // Fallback information
    pub fallback_used: Option<bool>,
    pub fallback_from_route_id: Option<String>,
    // Token statistics
    pub tokens_in: Option<i32>,
    pub tokens_out: Option<i32>,
    pub tokens_total: Option<i32>,
    pub cost_microcents: Option<i64>,
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,
    pub status: String,
    pub status_code: Option<i16>,
    pub error_message: Option<String>,
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,
    // Pipeline timing breakdown (extracted from metadata._pipeline_timing)
    pub pipeline_timing: Option<serde_json::Value>,
    // Handler-level timing (extracted from metadata._handler_timings)
    pub handler_timings: Option<serde_json::Value>,
    // Lifecycle timing (extracted from metadata._lifecycle)
    pub lifecycle_timing: Option<serde_json::Value>,
    // Retry attempts (extracted from metadata._retry_attempts)
    pub retry_attempts: Option<serde_json::Value>,
    // Trace context
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
    pub session_id: Option<String>,
    pub response_id: Option<String>,
    pub previous_response_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Stats info for service layer.
/// Cost is stored as microcents, DTO layer converts to USD.
#[derive(Debug, Clone)]
pub struct ChatLogStatsInfo {
    pub group_value: Option<String>,
    pub request_count: i64,
    pub success_count: i64,
    pub error_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    pub total_cost_microcents: i64,
    pub avg_latency_ms: Option<f64>,
    pub p95_latency_ms: Option<i32>,
}

/// Paginated chat logs result from service layer.
#[derive(Debug, Clone)]
pub struct PaginatedChatLogs {
    pub items: Vec<ChatLogInfo>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

impl ChatLogService {
    /// Create a new chat log service.
    pub fn new(store: Store) -> Self {
        let pool = store.pool().clone();
        let chat_log_store = ChatLogStore::new(pool);
        Self {
            store: chat_log_store,
        }
    }

    /// List chat logs with optional filtering and pagination.
    ///
    /// Note: organization_id is used to scope logs to the organization.
    /// Uses limit/offset pagination to match orthic-gateway format.
    pub async fn list_chat_logs(
        &self,
        organization_id: &str,
        query: ListChatLogsQuery,
    ) -> ConsoleResult<PaginatedChatLogs> {
        debug_!(organization_id = %organization_id, limit = ?query.limit, offset = ?query.offset, "Listing chat logs");

        let limit = query.limit.unwrap_or(20).clamp(1, 100);
        let offset = query.offset.unwrap_or(0).max(0);

        // Build storage query scoped by organization
        let storage_query = ChatLogQuery {
            logid: query.logid,
            api_key_id: query.api_key_id,
            organization_id: Some(organization_id.to_string()),
            workspace_id: query.workspace_id,
            route_id: query.route_id,
            model: query.model,
            provider: query.provider,
            status: query.status,
            risk_level: query.risk_level,
            start_time: query.start_time,
            end_time: query.end_time,
            min_tokens: query.min_tokens,
            max_tokens: query.max_tokens,
            limit: Some(limit),
            offset: Some(offset),
            order: query.order,
            user: None,
            metadata_key: None,
            metadata_filter: None,
            trace_id: query.trace_id,
            session_id: query.session_id,
        };

        // Get total count
        let count_query = ChatLogQuery {
            organization_id: Some(organization_id.to_string()),
            ..storage_query.clone()
        };
        let total = self.store.count(count_query).await?;

        // Get logs
        let logs = self.store.list(storage_query).await?;

        let items: Vec<ChatLogInfo> = logs.into_iter().map(ChatLogInfo::from).collect();

        debug_!(organization_id = %organization_id, count = items.len(), total = total, "Chat logs listed");
        Ok(PaginatedChatLogs {
            items,
            total,
            limit,
            offset,
        })
    }

    /// Get a single chat log by logid.
    pub async fn get_chat_log(
        &self,
        organization_id: &str,
        logid: &str,
    ) -> ConsoleResult<ChatLogInfo> {
        debug_!(organization_id = %organization_id, logid = %logid, "Getting chat log");

        let log = self.store.get(logid).await?;

        // Verify ownership via organization_id
        if log.organization_id.as_deref() != Some(organization_id) {
            warn_!(organization_id = %organization_id, logid = %logid, "Chat log access denied - org mismatch");
            return Err(ConsoleError::not_found(&format!("chat_log: {}", logid)));
        }

        Ok(ChatLogInfo::from(log))
    }

    /// Get aggregated statistics for chat logs.
    pub async fn get_stats(
        &self,
        organization_id: &str,
        query: ChatLogStatsQuery,
    ) -> ConsoleResult<Vec<ChatLogStatsInfo>> {
        debug_!(organization_id = %organization_id, group_by = ?query.group_by, "Getting chat log stats");
        let now = Utc::now();
        let start_time = query
            .start_time
            .unwrap_or_else(|| now - chrono::Duration::days(7));
        let end_time = query.end_time.unwrap_or(now);

        let group_by = match query.group_by.as_deref() {
            Some("provider") => StatsGroupBy::Provider,
            Some("status") => StatsGroupBy::Status,
            Some("hour") => StatsGroupBy::Hour,
            Some("day") => StatsGroupBy::Day,
            _ => StatsGroupBy::Model, // Default to model
        };

        let stats = self
            .store
            .stats(start_time, end_time, group_by, Some(organization_id), None)
            .await?;

        let items: Vec<ChatLogStatsInfo> = stats.into_iter().map(ChatLogStatsInfo::from).collect();

        debug_!(organization_id = %organization_id, count = items.len(), "Chat log stats retrieved");
        Ok(items)
    }

    /// Get a single chat log by logid with workspace isolation.
    pub async fn get_chat_log_by_logid_for_workspace(
        &self,
        logid: &str,
        workspace_id: &str,
    ) -> ConsoleResult<ChatLogInfo> {
        debug_!(logid = %logid, workspace_id = %workspace_id, "Getting chat log by logid for workspace");

        let log = self
            .store
            .get_by_logid_for_workspace(logid, workspace_id)
            .await
            .map_err(|e| match e {
                orthic_storage::StorageError::NotFound(_) => {
                    ConsoleError::not_found(&format!("chat_log by logid: {}", logid))
                }
                _ => ConsoleError::internal(e.to_string()),
            })?;

        Ok(ChatLogInfo::from(log))
    }

    /// List chat logs for a specific route with workspace isolation.
    pub async fn list_chat_logs_by_route_for_workspace(
        &self,
        route_id: &str,
        workspace_id: &str,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> ConsoleResult<Vec<ChatLogInfo>> {
        debug_!(route_id = %route_id, workspace_id = %workspace_id, "Listing chat logs by route for workspace");

        let limit = limit.unwrap_or(20).clamp(1, 100);
        let offset = offset.unwrap_or(0).max(0);

        let logs = self
            .store
            .list_by_route_for_workspace(route_id, workspace_id, limit, offset)
            .await?;

        let items: Vec<ChatLogInfo> = logs.into_iter().map(ChatLogInfo::from).collect();

        debug_!(route_id = %route_id, workspace_id = %workspace_id, count = items.len(), "Chat logs by route retrieved");
        Ok(items)
    }

    /// List sessions with pagination.
    pub async fn list_sessions(
        &self,
        organization_id: &str,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> ConsoleResult<PaginatedSessions> {
        let limit = limit.unwrap_or(20).clamp(1, 100);
        let offset = offset.unwrap_or(0).max(0);

        let total = self.store.count_sessions(organization_id).await?;
        let summaries = self
            .store
            .list_sessions(organization_id, limit, offset)
            .await?;

        let items: Vec<SessionInfo> = summaries.into_iter().map(SessionInfo::from).collect();

        debug_!(organization_id = %organization_id, count = items.len(), total = total, "Sessions listed");
        Ok(PaginatedSessions {
            items,
            total,
            limit,
            offset,
        })
    }

    /// Get a session's requests by session_id.
    pub async fn get_session(
        &self,
        organization_id: &str,
        session_id: &str,
    ) -> ConsoleResult<SessionDetailInfo> {
        let logs = self
            .store
            .get_session_requests(session_id, organization_id)
            .await?;

        if logs.is_empty() {
            return Err(ConsoleError::not_found(&format!("session: {session_id}")));
        }

        let requests: Vec<ChatLogInfo> = logs.into_iter().map(ChatLogInfo::from).collect();

        // Compute aggregate stats
        let total_tokens_in: i64 = requests
            .iter()
            .filter_map(|r| r.tokens_in)
            .map(|t| t as i64)
            .sum();
        let total_tokens_out: i64 = requests
            .iter()
            .filter_map(|r| r.tokens_out)
            .map(|t| t as i64)
            .sum();
        let total_cost: i64 = requests.iter().filter_map(|r| r.cost_microcents).sum();
        let success_count = requests.iter().filter(|r| r.status == "success").count() as i64;
        let error_count = requests.len() as i64 - success_count;

        Ok(SessionDetailInfo {
            session_id: session_id.to_string(),
            request_count: requests.len() as i64,
            total_tokens_in,
            total_tokens_out,
            total_cost_microcents: total_cost,
            success_count,
            error_count,
            requests,
        })
    }
}

/// Session summary info.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub session_id: String,
    pub request_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    pub total_cost_microcents: i64,
    pub avg_latency_ms: Option<f64>,
    pub success_count: i64,
    pub error_count: i64,
    pub models: Vec<String>,
    pub first_request_at: DateTime<Utc>,
    pub last_request_at: DateTime<Utc>,
}

impl From<SessionSummary> for SessionInfo {
    fn from(s: SessionSummary) -> Self {
        Self {
            session_id: s.session_id,
            request_count: s.request_count,
            total_tokens_in: s.total_tokens_in,
            total_tokens_out: s.total_tokens_out,
            total_cost_microcents: s.total_cost_microcents,
            avg_latency_ms: s.avg_latency_ms,
            success_count: s.success_count,
            error_count: s.error_count,
            models: s.models.unwrap_or_default(),
            first_request_at: s.first_request_at,
            last_request_at: s.last_request_at,
        }
    }
}

/// Session detail with all requests.
#[derive(Debug, Clone)]
pub struct SessionDetailInfo {
    pub session_id: String,
    pub request_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    pub total_cost_microcents: i64,
    pub success_count: i64,
    pub error_count: i64,
    pub requests: Vec<ChatLogInfo>,
}

/// Paginated sessions result.
#[derive(Debug, Clone)]
pub struct PaginatedSessions {
    pub items: Vec<SessionInfo>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

impl From<ChatLog> for ChatLogInfo {
    fn from(log: ChatLog) -> Self {
        // Parse tools_used from JSON
        let tools_used = log
            .tools_used
            .and_then(|v| serde_json::from_value::<Vec<ToolUsageInfo>>(v).ok());

        // Extract pipeline timing from metadata._pipeline_timing
        let pipeline_timing = log
            .metadata
            .as_ref()
            .and_then(|m| m.get("_pipeline_timing").cloned());

        // Extract handler-level timing from metadata._handler_timings
        let handler_timings = log
            .metadata
            .as_ref()
            .and_then(|m| m.get("_handler_timings").cloned());

        // Extract lifecycle timing from metadata._lifecycle
        let lifecycle_timing = log
            .metadata
            .as_ref()
            .and_then(|m| m.get("_lifecycle").cloned());

        // Extract retry attempts from metadata._retry_attempts
        let retry_attempts = log
            .metadata
            .as_ref()
            .and_then(|m| m.get("_retry_attempts").cloned());

        Self {
            logid: log.logid,
            api_key_id: log.api_key_id,
            workspace_id: log.workspace_id,
            organization_id: log.organization_id,
            model: log.model,
            provider: log.provider,
            provider_id: log.provider_id,
            route_id: log.route_id,
            is_streaming: log.is_streaming,
            prompt_content: log.prompt_content,
            response_content: log.response_content,
            tools_used,
            fallback_used: log.fallback_used,
            fallback_from_route_id: log.fallback_from_route_id,
            tokens_in: log.tokens_in,
            tokens_out: log.tokens_out,
            tokens_total: log.tokens_total,
            cost_microcents: log.cost_microcents,
            latency_ms: log.latency_ms,
            ttft_ms: log.ttft_ms,
            status: log.status,
            status_code: log.status_code,
            error_message: log.error_message,
            risk_level: log.risk_level,
            risk_types: log.risk_types,
            pipeline_timing,
            handler_timings,
            lifecycle_timing,
            retry_attempts,
            trace_id: log.trace_id,
            span_id: log.span_id,
            session_id: log.session_id,
            response_id: log.response_id,
            previous_response_id: log.previous_response_id,
            created_at: log.created_at,
        }
    }
}

impl From<ChatLogStats> for ChatLogStatsInfo {
    fn from(stats: ChatLogStats) -> Self {
        Self {
            group_value: stats.group_value,
            request_count: stats.request_count,
            success_count: stats.success_count,
            error_count: stats.error_count,
            total_tokens_in: stats.total_tokens_in,
            total_tokens_out: stats.total_tokens_out,
            total_cost_microcents: stats.total_cost_microcents,
            avg_latency_ms: stats.avg_latency_ms,
            p95_latency_ms: stats.p95_latency_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_chat_logs_query_defaults() {
        let query = ListChatLogsQuery::default();
        assert!(query.api_key_id.is_none());
        assert!(query.model.is_none());
        assert!(query.limit.is_none());
        assert!(query.offset.is_none());
    }

    #[test]
    fn test_chat_log_stats_query_defaults() {
        let query = ChatLogStatsQuery::default();
        assert!(query.start_time.is_none());
        assert!(query.end_time.is_none());
        assert!(query.group_by.is_none());
    }

    #[test]
    fn test_list_chat_logs_query_with_filters() {
        let now = Utc::now();
        let query = ListChatLogsQuery {
            logid: Some("log_123".to_string()),
            api_key_id: Some("key_456".to_string()),
            workspace_id: Some("ws_789".to_string()),
            route_id: Some("rt_abc".to_string()),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            status: Some("success".to_string()),
            risk_level: Some("low".to_string()),
            start_time: Some(now),
            end_time: Some(now),
            min_tokens: Some(100),
            max_tokens: Some(1000),
            limit: Some(50),
            offset: Some(10),
            order: Some("desc".to_string()),
            trace_id: None,
            session_id: None,
        };

        assert_eq!(query.logid, Some("log_123".to_string()));
        assert_eq!(query.api_key_id, Some("key_456".to_string()));
        assert_eq!(query.workspace_id, Some("ws_789".to_string()));
        assert_eq!(query.model, Some("gpt-4".to_string()));
        assert_eq!(query.limit, Some(50));
        assert_eq!(query.offset, Some(10));
    }

    #[test]
    fn test_chat_log_stats_query_with_filters() {
        let now = Utc::now();
        let query = ChatLogStatsQuery {
            start_time: Some(now),
            end_time: Some(now),
            group_by: Some("model".to_string()),
        };

        assert!(query.start_time.is_some());
        assert!(query.end_time.is_some());
        assert_eq!(query.group_by, Some("model".to_string()));
    }

    #[test]
    fn test_chat_log_info_struct() {
        let now = Utc::now();
        let info = ChatLogInfo {
            logid: "log_123".to_string(),
            api_key_id: Some("key_789".to_string()),
            workspace_id: Some("ws_abc".to_string()),
            organization_id: Some("org_abc".to_string()),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            provider_id: Some("prov_123".to_string()),
            route_id: Some("rt_456".to_string()),
            is_streaming: Some(true),
            prompt_content: Some("Hello, world!".to_string()),
            response_content: Some("Hi there!".to_string()),
            tools_used: None,
            fallback_used: Some(false),
            fallback_from_route_id: None,
            tokens_in: Some(10),
            tokens_out: Some(5),
            tokens_total: Some(15),
            cost_microcents: Some(100_000),
            latency_ms: Some(150),
            ttft_ms: Some(50),
            status: "success".to_string(),
            status_code: Some(200),
            error_message: None,
            risk_level: Some("low".to_string()),
            risk_types: None,
            pipeline_timing: None,
            handler_timings: None,
            lifecycle_timing: None,
            retry_attempts: None,
            trace_id: None,
            span_id: None,
            session_id: None,
            response_id: None,
            previous_response_id: None,
            created_at: now,
        };

        assert_eq!(info.logid, "log_123");
        assert_eq!(info.model, Some("gpt-4".to_string()));
        assert_eq!(info.tokens_total, Some(15));
        assert_eq!(info.status, "success");
    }

    #[test]
    fn test_chat_log_stats_info_struct() {
        let info = ChatLogStatsInfo {
            group_value: Some("gpt-4".to_string()),
            request_count: 1000,
            success_count: 950,
            error_count: 50,
            total_tokens_in: 500_000,
            total_tokens_out: 250_000,
            total_cost_microcents: 750_000_000,
            avg_latency_ms: Some(150.5),
            p95_latency_ms: Some(300),
        };

        assert_eq!(info.group_value, Some("gpt-4".to_string()));
        assert_eq!(info.request_count, 1000);
        assert_eq!(info.success_count, 950);
        assert_eq!(info.error_count, 50);
    }

    #[test]
    fn test_paginated_chat_logs_struct() {
        let now = Utc::now();
        let items = vec![ChatLogInfo {
            logid: "log_1".to_string(),
            api_key_id: None,
            workspace_id: None,
            organization_id: None,
            model: Some("gpt-4".to_string()),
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
            tokens_total: None,
            cost_microcents: None,
            latency_ms: None,
            ttft_ms: None,
            status: "success".to_string(),
            status_code: None,
            error_message: None,
            risk_level: None,
            risk_types: None,
            pipeline_timing: None,
            handler_timings: None,
            lifecycle_timing: None,
            retry_attempts: None,
            trace_id: None,
            span_id: None,
            session_id: None,
            response_id: None,
            previous_response_id: None,
            created_at: now,
        }];

        let paginated = PaginatedChatLogs {
            items,
            total: 1,
            limit: 20,
            offset: 0,
        };

        assert_eq!(paginated.items.len(), 1);
        assert_eq!(paginated.total, 1);
        assert_eq!(paginated.limit, 20);
        assert_eq!(paginated.offset, 0);
    }

    #[test]
    fn test_tool_usage_info_struct() {
        let tool = ToolUsageInfo {
            name: "get_weather".to_string(),
            arguments: Some(serde_json::json!({"location": "Tokyo"})),
            result: Some(serde_json::json!({"temperature": 25, "condition": "sunny"})),
        };

        assert_eq!(tool.name, "get_weather");
        assert!(tool.arguments.is_some());
        assert!(tool.result.is_some());
    }

    #[test]
    fn test_limit_bounds() {
        // Test limit clamping logic similar to list_chat_logs
        let limit = 200i64.clamp(1, 100);
        assert_eq!(limit, 100);

        let limit = 0i64.clamp(1, 100);
        assert_eq!(limit, 1);

        let limit = 20i64.clamp(1, 100);
        assert_eq!(limit, 20);
    }

    #[test]
    fn test_offset_bounds() {
        // Test offset max logic similar to list_chat_logs
        let raw: i64 = -10;
        let offset = raw.max(0);
        assert_eq!(offset, 0);

        let raw: i64 = 50;
        let offset = raw.max(0);
        assert_eq!(offset, 50);

        let raw: i64 = 0;
        let offset = raw.max(0);
        assert_eq!(offset, 0);
    }

    #[test]
    fn test_stats_group_by_mapping() {
        // Test group_by string to StatsGroupBy conversion
        let test_cases = vec![
            ("provider", "Provider"),
            ("status", "Status"),
            ("hour", "Hour"),
            ("day", "Day"),
            ("unknown", "Model"), // Default
        ];

        for (input, expected) in test_cases {
            let group_by = match input {
                "provider" => "Provider",
                "status" => "Status",
                "hour" => "Hour",
                "day" => "Day",
                _ => "Model",
            };
            assert_eq!(group_by, expected, "Failed for input: {}", input);
        }
    }

    #[test]
    fn test_list_chat_logs_query_deserialize() {
        let json = r#"{
            "logid": "log_123",
            "api_key_id": "key_456",
            "workspace_id": "ws_789",
            "model": "gpt-4",
            "status": "success",
            "limit": 50,
            "offset": 10
        }"#;

        let query: ListChatLogsQuery = serde_json::from_str(json).unwrap();
        assert_eq!(query.logid, Some("log_123".to_string()));
        assert_eq!(query.api_key_id, Some("key_456".to_string()));
        assert_eq!(query.workspace_id, Some("ws_789".to_string()));
        assert_eq!(query.model, Some("gpt-4".to_string()));
        assert_eq!(query.limit, Some(50));
        assert_eq!(query.offset, Some(10));
    }

    #[test]
    fn test_chat_log_stats_query_deserialize() {
        let json = r#"{
            "start_time": "2025-01-01T00:00:00Z",
            "end_time": "2025-01-31T23:59:59Z",
            "group_by": "model"
        }"#;

        let query: ChatLogStatsQuery = serde_json::from_str(json).unwrap();
        assert!(query.start_time.is_some());
        assert!(query.end_time.is_some());
        assert_eq!(query.group_by, Some("model".to_string()));
    }
}
