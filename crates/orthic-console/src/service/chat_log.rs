//! Chat logs service for orthic-console.
//!
//! Provides business logic for querying LLM chat logs including:
//! - List with filtering and pagination
//! - Get single log by request_id
//! - Statistics with grouping

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use orthic_storage::{ChatLog, ChatLogQuery, ChatLogStats, ChatLogStore, StatsGroupBy, Store};
use serde::Deserialize;

/// Chat log service.
pub struct ChatLogService {
    store: ChatLogStore,
}

/// Query parameters for listing chat logs.
/// Uses limit/offset pagination to match airlock-gateway.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListChatLogsQuery {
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
pub struct ChatLogStatsQuery {
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub group_by: Option<String>,
}

/// Chat log info for service layer.
/// Cost is stored as microcents, DTO layer converts to USD.
#[derive(Debug, Clone)]
pub struct ChatLogInfo {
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
        let chat_log_store = ChatLogStore::new(store.pool().clone());
        Self {
            store: chat_log_store,
        }
    }

    /// List chat logs with optional filtering and pagination.
    ///
    /// Note: owner_id is used to scope logs to user's API keys.
    /// Uses limit/offset pagination to match airlock-gateway format.
    pub async fn list_chat_logs(
        &self,
        owner_id: &str,
        query: ListChatLogsQuery,
    ) -> ConsoleResult<PaginatedChatLogs> {
        let limit = query.limit.unwrap_or(20).clamp(1, 100);
        let offset = query.offset.unwrap_or(0).max(0);

        // Build storage query
        // Note: In a real implementation, we'd filter by owner_id through API keys
        // For now, we use organization_id as the owner scope
        let storage_query = ChatLogQuery {
            api_key_id: query.api_key_id,
            organization_id: Some(owner_id.to_string()),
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
        };

        // Get total count
        let count_query = ChatLogQuery {
            organization_id: Some(owner_id.to_string()),
            ..storage_query.clone()
        };
        let total = self
            .store
            .count(count_query)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Get logs
        let logs = self
            .store
            .list(storage_query)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        let items: Vec<ChatLogInfo> = logs.into_iter().map(ChatLogInfo::from).collect();

        Ok(PaginatedChatLogs {
            items,
            total,
            limit,
            offset,
        })
    }

    /// Get a single chat log by request_id.
    pub async fn get_chat_log(
        &self,
        owner_id: &str,
        request_id: &str,
    ) -> ConsoleResult<ChatLogInfo> {
        let log = self
            .store
            .get(request_id)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Verify ownership via organization_id
        if log.organization_id.as_deref() != Some(owner_id) {
            return Err(ConsoleError::not_found(&format!(
                "chat_log: {}",
                request_id
            )));
        }

        Ok(ChatLogInfo::from(log))
    }

    /// Get aggregated statistics for chat logs.
    pub async fn get_stats(
        &self,
        owner_id: &str,
        query: ChatLogStatsQuery,
    ) -> ConsoleResult<Vec<ChatLogStatsInfo>> {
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
            .stats(start_time, end_time, group_by, Some(owner_id), None)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        let items: Vec<ChatLogStatsInfo> = stats.into_iter().map(ChatLogStatsInfo::from).collect();

        Ok(items)
    }
}

impl From<ChatLog> for ChatLogInfo {
    fn from(log: ChatLog) -> Self {
        Self {
            request_id: log.request_id,
            api_key_id: log.api_key_id,
            organization_id: log.organization_id,
            team_id: log.team_id,
            model: log.model,
            provider: log.provider,
            endpoint_id: log.endpoint_id,
            is_streaming: log.is_streaming,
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
}
