//! Chat log storage operations.
//!
//! High-frequency LLM chat API logs with optimized queries.
//! Separate from audit_logs for performance. 7-day retention by default.

use crate::models::{ChatLog, ChatLogChangeset};
use crate::{DbPool, StorageError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Storage operations for chat logs.
#[derive(Clone)]
pub struct ChatLogStore {
    pool: DbPool,
}

/// Query parameters for listing chat logs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatLogQuery {
    pub logid: Option<String>,
    pub api_key_id: Option<String>,
    pub organization_id: Option<String>,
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
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    pub order: Option<String>, // "asc" or "desc"
    /// Filter by user attribution (from metadata._user)
    pub user: Option<String>,
    /// Filter by metadata key existence
    pub metadata_key: Option<String>,
    /// Filter by metadata key-value (JSONB contains)
    pub metadata_filter: Option<serde_json::Value>,
    /// Filter by trace ID
    pub trace_id: Option<String>,
    /// Filter by session ID
    pub session_id: Option<String>,
}

/// Aggregated statistics for chat logs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatLogStats {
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

/// Summary of a session (grouped by session_id).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub request_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    pub total_cost_microcents: i64,
    pub avg_latency_ms: Option<f64>,
    pub success_count: i64,
    pub error_count: i64,
    pub models: Option<Vec<String>>,
    pub first_request_at: chrono::DateTime<Utc>,
    pub last_request_at: chrono::DateTime<Utc>,
}

/// Group by options for stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsGroupBy {
    Model,
    Provider,
    Status,
    Hour,
    Day,
}

impl ChatLogStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Insert or update a chat log entry.
    ///
    /// Uses UPSERT: the pre-request audit handler creates the initial row,
    /// then the post-response audit handler updates it with tokens, cost,
    /// latency, content, and final status. COALESCE prefers new non-NULL
    /// values over existing ones.
    pub async fn insert(&self, entry: ChatLogChangeset) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO chat_logs
                (logid, api_key_id, workspace_id, organization_id,
                 model, provider, provider_id, route_id, is_streaming,
                 prompt_content, response_content, tools_used,
                 fallback_used, fallback_from_route_id,
                 tokens_in, tokens_out, cost_microcents,
                 latency_ms, ttft_ms,
                 status, status_code, error_message,
                 risk_level, risk_types, metadata,
                 trace_id, span_id, parent_span_id, session_id,
                 response_id, previous_response_id,
                 chain_hash, previous_hash)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33)
            ON CONFLICT (logid) DO UPDATE SET
                api_key_id = COALESCE(EXCLUDED.api_key_id, chat_logs.api_key_id),
                workspace_id = COALESCE(EXCLUDED.workspace_id, chat_logs.workspace_id),
                organization_id = COALESCE(EXCLUDED.organization_id, chat_logs.organization_id),
                model = COALESCE(EXCLUDED.model, chat_logs.model),
                provider = COALESCE(EXCLUDED.provider, chat_logs.provider),
                provider_id = COALESCE(EXCLUDED.provider_id, chat_logs.provider_id),
                route_id = COALESCE(EXCLUDED.route_id, chat_logs.route_id),
                is_streaming = COALESCE(EXCLUDED.is_streaming, chat_logs.is_streaming),
                prompt_content = COALESCE(EXCLUDED.prompt_content, chat_logs.prompt_content),
                response_content = COALESCE(EXCLUDED.response_content, chat_logs.response_content),
                tools_used = COALESCE(EXCLUDED.tools_used, chat_logs.tools_used),
                fallback_used = COALESCE(EXCLUDED.fallback_used, chat_logs.fallback_used),
                fallback_from_route_id = COALESCE(EXCLUDED.fallback_from_route_id, chat_logs.fallback_from_route_id),
                tokens_in = COALESCE(EXCLUDED.tokens_in, chat_logs.tokens_in),
                tokens_out = COALESCE(EXCLUDED.tokens_out, chat_logs.tokens_out),
                cost_microcents = COALESCE(EXCLUDED.cost_microcents, chat_logs.cost_microcents),
                latency_ms = COALESCE(EXCLUDED.latency_ms, chat_logs.latency_ms),
                ttft_ms = COALESCE(EXCLUDED.ttft_ms, chat_logs.ttft_ms),
                status = COALESCE(EXCLUDED.status, chat_logs.status),
                status_code = COALESCE(EXCLUDED.status_code, chat_logs.status_code),
                error_message = COALESCE(EXCLUDED.error_message, chat_logs.error_message),
                risk_level = COALESCE(EXCLUDED.risk_level, chat_logs.risk_level),
                risk_types = COALESCE(EXCLUDED.risk_types, chat_logs.risk_types),
                metadata = COALESCE(EXCLUDED.metadata, chat_logs.metadata),
                trace_id = COALESCE(EXCLUDED.trace_id, chat_logs.trace_id),
                span_id = COALESCE(EXCLUDED.span_id, chat_logs.span_id),
                parent_span_id = COALESCE(EXCLUDED.parent_span_id, chat_logs.parent_span_id),
                session_id = COALESCE(EXCLUDED.session_id, chat_logs.session_id),
                response_id = COALESCE(EXCLUDED.response_id, chat_logs.response_id),
                previous_response_id = COALESCE(EXCLUDED.previous_response_id, chat_logs.previous_response_id),
                chain_hash = COALESCE(EXCLUDED.chain_hash, chat_logs.chain_hash),
                previous_hash = COALESCE(EXCLUDED.previous_hash, chat_logs.previous_hash)
            RETURNING id
            "#,
        )
        .bind(&entry.logid)
        .bind(&entry.api_key_id)
        .bind(&entry.workspace_id)
        .bind(&entry.organization_id)
        .bind(&entry.model)
        .bind(&entry.provider)
        .bind(&entry.provider_id)
        .bind(&entry.route_id)
        .bind(entry.is_streaming)
        .bind(&entry.prompt_content)
        .bind(&entry.response_content)
        .bind(&entry.tools_used)
        .bind(entry.fallback_used)
        .bind(&entry.fallback_from_route_id)
        .bind(entry.tokens_in)
        .bind(entry.tokens_out)
        .bind(entry.cost_microcents)
        .bind(entry.latency_ms)
        .bind(entry.ttft_ms)
        .bind(&entry.status)
        .bind(entry.status_code)
        .bind(&entry.error_message)
        .bind(&entry.risk_level)
        .bind(&entry.risk_types)
        .bind(&entry.metadata)
        .bind(&entry.trace_id)
        .bind(&entry.span_id)
        .bind(&entry.parent_span_id)
        .bind(&entry.session_id)
        .bind(&entry.response_id)
        .bind(&entry.previous_response_id)
        .bind(&entry.chain_hash)
        .bind(&entry.previous_hash)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// Get a single chat log by logid.
    pub async fn get(&self, logid: &str) -> Result<ChatLog, StorageError> {
        sqlx::query_as::<_, ChatLog>(
            r#"
            SELECT id, logid, api_key_id, workspace_id, organization_id,
                   model, provider, provider_id, route_id, is_streaming,
                   prompt_content, response_content, tools_used,
                   fallback_used, fallback_from_route_id,
                   tokens_in, tokens_out, tokens_total,
                   cost_microcents, latency_ms, ttft_ms,
                   status, status_code, error_message,
                   risk_level, risk_types, metadata,
                   trace_id, span_id, parent_span_id, session_id,
                   response_id, previous_response_id,
                   chain_hash, previous_hash, created_at
            FROM chat_logs
            WHERE logid = $1
            "#,
        )
        .bind(logid)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("chat_log: {logid}")))
    }

    /// Get a single chat log by logid.
    pub async fn get_by_logid(&self, logid: &str) -> Result<ChatLog, StorageError> {
        self.get(logid).await
    }

    /// Get a single chat log by logid with workspace isolation.
    /// Returns error if log does not belong to the specified workspace.
    pub async fn get_by_logid_for_workspace(
        &self,
        logid: &str,
        workspace_id: &str,
    ) -> Result<ChatLog, StorageError> {
        sqlx::query_as::<_, ChatLog>(
            r#"
            SELECT id, logid, api_key_id, workspace_id, organization_id,
                   model, provider, provider_id, route_id, is_streaming,
                   prompt_content, response_content, tools_used,
                   fallback_used, fallback_from_route_id,
                   tokens_in, tokens_out, tokens_total,
                   cost_microcents, latency_ms, ttft_ms,
                   status, status_code, error_message,
                   risk_level, risk_types, metadata,
                   trace_id, span_id, parent_span_id, session_id,
                   response_id, previous_response_id,
                   chain_hash, previous_hash, created_at
            FROM chat_logs
            WHERE logid = $1 AND workspace_id = $2
            "#,
        )
        .bind(logid)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!(
                "chat_log by logid: {logid} for workspace: {workspace_id}"
            ))
        })
    }

    /// List chat logs with optional filters.
    pub async fn list(&self, query: ChatLogQuery) -> Result<Vec<ChatLog>, StorageError> {
        let limit = query.limit.unwrap_or(100).min(1000);
        let offset = query.offset.unwrap_or(0);
        let order = match query.order.as_deref() {
            Some("asc") => "ASC",
            _ => "DESC",
        };

        // Build dynamic query
        let mut sql = String::from(
            r#"
            SELECT id, logid, api_key_id, workspace_id, organization_id,
                   model, provider, provider_id, route_id, is_streaming,
                   prompt_content, response_content, tools_used,
                   fallback_used, fallback_from_route_id,
                   tokens_in, tokens_out, tokens_total,
                   cost_microcents, latency_ms, ttft_ms,
                   status, status_code, error_message,
                   risk_level, risk_types, metadata,
                   trace_id, span_id, parent_span_id, session_id,
                   response_id, previous_response_id,
                   chain_hash, previous_hash, created_at
            FROM chat_logs
            WHERE 1=1
            "#,
        );

        let mut param_idx = 1;
        let mut bindings: Vec<QueryBinding> = Vec::new();

        if let Some(ref v) = query.logid {
            sql.push_str(&format!(" AND logid = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.api_key_id {
            sql.push_str(&format!(" AND api_key_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.organization_id {
            sql.push_str(&format!(" AND organization_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.workspace_id {
            sql.push_str(&format!(" AND workspace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.route_id {
            sql.push_str(&format!(" AND route_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.model {
            sql.push_str(&format!(" AND model = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.provider {
            sql.push_str(&format!(" AND provider = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.status {
            sql.push_str(&format!(" AND status = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.risk_level {
            sql.push_str(&format!(" AND risk_level = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(v) = query.start_time {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.end_time {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.min_tokens {
            sql.push_str(&format!(" AND tokens_total >= ${param_idx}"));
            bindings.push(QueryBinding::Int(v));
            param_idx += 1;
        }

        if let Some(v) = query.max_tokens {
            sql.push_str(&format!(" AND tokens_total <= ${param_idx}"));
            bindings.push(QueryBinding::Int(v));
            param_idx += 1;
        }

        // Metadata filters
        if let Some(ref user) = query.user {
            sql.push_str(&format!(" AND metadata->>'_user' = ${param_idx}"));
            bindings.push(QueryBinding::String(user.clone()));
            param_idx += 1;
        }

        if let Some(ref key) = query.metadata_key {
            sql.push_str(&format!(" AND metadata ? ${param_idx}"));
            bindings.push(QueryBinding::String(key.clone()));
            param_idx += 1;
        }

        if let Some(ref filter) = query.metadata_filter {
            sql.push_str(&format!(" AND metadata @> ${param_idx}"));
            bindings.push(QueryBinding::Json(filter.clone()));
            param_idx += 1;
        }

        // Trace context filters
        if let Some(ref v) = query.trace_id {
            sql.push_str(&format!(" AND trace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.session_id {
            sql.push_str(&format!(" AND session_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            let _ = param_idx;
        }

        sql.push_str(&format!(" ORDER BY created_at {order}"));
        sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));

        // Execute with bindings
        let mut sqlx_query = sqlx::query_as::<_, ChatLog>(&sql);
        for binding in bindings {
            sqlx_query = match binding {
                QueryBinding::String(v) => sqlx_query.bind(v),
                QueryBinding::DateTime(v) => sqlx_query.bind(v),
                QueryBinding::Int(v) => sqlx_query.bind(v),
                QueryBinding::Json(v) => sqlx_query.bind(v),
            };
        }

        sqlx_query.fetch_all(&self.pool).await.map_err(Into::into)
    }

    /// List chat logs for a specific route with workspace isolation.
    pub async fn list_by_route_for_workspace(
        &self,
        route_id: &str,
        workspace_id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<ChatLog>, StorageError> {
        sqlx::query_as::<_, ChatLog>(
            r#"
            SELECT id, logid, api_key_id, workspace_id, organization_id,
                   model, provider, provider_id, route_id, is_streaming,
                   prompt_content, response_content, tools_used,
                   fallback_used, fallback_from_route_id,
                   tokens_in, tokens_out, tokens_total,
                   cost_microcents, latency_ms, ttft_ms,
                   status, status_code, error_message,
                   risk_level, risk_types, metadata,
                   trace_id, span_id, parent_span_id, session_id,
                   response_id, previous_response_id,
                   chain_hash, previous_hash, created_at
            FROM chat_logs
            WHERE route_id = $1 AND workspace_id = $2
            ORDER BY created_at DESC
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(route_id)
        .bind(workspace_id)
        .bind(limit.min(1000))
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Count chat logs matching the query.
    ///
    /// Supports all the same filters as `list()` for consistency.
    pub async fn count(&self, query: ChatLogQuery) -> Result<i64, StorageError> {
        // Build count query with same filters as list()
        let mut sql = String::from("SELECT COUNT(*) FROM chat_logs WHERE 1=1");

        let mut param_idx = 1;
        let mut bindings: Vec<QueryBinding> = Vec::new();

        if let Some(ref v) = query.logid {
            sql.push_str(&format!(" AND logid = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.api_key_id {
            sql.push_str(&format!(" AND api_key_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.organization_id {
            sql.push_str(&format!(" AND organization_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.workspace_id {
            sql.push_str(&format!(" AND workspace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.route_id {
            sql.push_str(&format!(" AND route_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.model {
            sql.push_str(&format!(" AND model = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.provider {
            sql.push_str(&format!(" AND provider = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.status {
            sql.push_str(&format!(" AND status = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.risk_level {
            sql.push_str(&format!(" AND risk_level = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(v) = query.start_time {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.end_time {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.min_tokens {
            sql.push_str(&format!(" AND tokens_total >= ${param_idx}"));
            bindings.push(QueryBinding::Int(v));
            param_idx += 1;
        }

        if let Some(v) = query.max_tokens {
            sql.push_str(&format!(" AND tokens_total <= ${param_idx}"));
            bindings.push(QueryBinding::Int(v));
            param_idx += 1;
        }

        // Metadata filters
        if let Some(ref user) = query.user {
            sql.push_str(&format!(" AND metadata->>'_user' = ${param_idx}"));
            bindings.push(QueryBinding::String(user.clone()));
            param_idx += 1;
        }

        if let Some(ref key) = query.metadata_key {
            sql.push_str(&format!(" AND metadata ? ${param_idx}"));
            bindings.push(QueryBinding::String(key.clone()));
            param_idx += 1;
        }

        if let Some(ref filter) = query.metadata_filter {
            sql.push_str(&format!(" AND metadata @> ${param_idx}"));
            bindings.push(QueryBinding::Json(filter.clone()));
            param_idx += 1;
        }

        // Trace context filters
        if let Some(ref v) = query.trace_id {
            sql.push_str(&format!(" AND trace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.session_id {
            sql.push_str(&format!(" AND session_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            let _ = param_idx;
        }

        let mut sqlx_query = sqlx::query_as::<_, (i64,)>(&sql);
        for binding in bindings {
            sqlx_query = match binding {
                QueryBinding::String(v) => sqlx_query.bind(v),
                QueryBinding::DateTime(v) => sqlx_query.bind(v),
                QueryBinding::Int(v) => sqlx_query.bind(v),
                QueryBinding::Json(v) => sqlx_query.bind(v),
            };
        }

        let row = sqlx_query.fetch_one(&self.pool).await?;
        Ok(row.0)
    }

    /// Get aggregated statistics.
    ///
    /// # Authorization
    /// - `api_key_ids`: If provided, only include logs for these API keys (for user-scoped access)
    /// - `organization_id`: If provided, only include logs for this organization
    pub async fn stats(
        &self,
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
        group_by: StatsGroupBy,
        organization_id: Option<&str>,
        api_key_ids: Option<&[String]>,
    ) -> Result<Vec<ChatLogStats>, StorageError> {
        let group_column = match group_by {
            StatsGroupBy::Model => "model",
            StatsGroupBy::Provider => "provider",
            StatsGroupBy::Status => "status",
            StatsGroupBy::Hour => "date_trunc('hour', created_at)",
            StatsGroupBy::Day => "date_trunc('day', created_at)",
        };

        let select_group = match group_by {
            StatsGroupBy::Hour | StatsGroupBy::Day => {
                format!("{group_column}::text as group_value")
            }
            _ => format!("{group_column} as group_value"),
        };

        // Build WHERE clause based on filters
        let (where_clause, param_count) = match (organization_id.is_some(), api_key_ids) {
            (true, Some(keys)) if !keys.is_empty() => {
                let placeholders: Vec<String> =
                    (4..=3 + keys.len()).map(|i| format!("${i}")).collect();
                (
                    format!(
                        "created_at >= $1 AND created_at <= $2 AND organization_id = $3 AND api_key_id = ANY(ARRAY[{}])",
                        placeholders.join(", ")
                    ),
                    3 + keys.len(),
                )
            }
            (true, _) => (
                "created_at >= $1 AND created_at <= $2 AND organization_id = $3".to_string(),
                3,
            ),
            (false, Some(keys)) if !keys.is_empty() => {
                let placeholders: Vec<String> =
                    (3..=2 + keys.len()).map(|i| format!("${i}")).collect();
                (
                    format!(
                        "created_at >= $1 AND created_at <= $2 AND api_key_id = ANY(ARRAY[{}])",
                        placeholders.join(", ")
                    ),
                    2 + keys.len(),
                )
            }
            (false, _) => ("created_at >= $1 AND created_at <= $2".to_string(), 2),
        };
        let _ = param_count; // Used in building placeholders above

        let sql = format!(
            r#"
            SELECT
                {select_group},
                COUNT(*) as request_count,
                COUNT(*) FILTER (WHERE status = 'success') as success_count,
                COUNT(*) FILTER (WHERE status != 'success') as error_count,
                COALESCE(SUM(tokens_in), 0)::int8 as total_tokens_in,
                COALESCE(SUM(tokens_out), 0)::int8 as total_tokens_out,
                COALESCE(SUM(cost_microcents), 0)::int8 as total_cost_microcents,
                AVG(latency_ms)::float8 as avg_latency_ms,
                PERCENTILE_CONT(0.95) WITHIN GROUP (ORDER BY latency_ms)::int4 as p95_latency_ms
            FROM chat_logs
            WHERE {where_clause}
            GROUP BY {group_column}
            ORDER BY request_count DESC
            "#
        );

        // Build and execute query with appropriate bindings
        let mut query = sqlx::query_as::<_, ChatLogStats>(&sql)
            .bind(start_time)
            .bind(end_time);

        if let Some(org_id) = organization_id {
            query = query.bind(org_id);
        }

        if let Some(keys) = api_key_ids {
            for key in keys {
                query = query.bind(key);
            }
        }

        let rows: Vec<ChatLogStats> = query.fetch_all(&self.pool).await?;

        Ok(rows)
    }

    /// List sessions grouped by session_id with aggregate stats.
    ///
    /// Returns one row per session with request count, token totals, cost, latency,
    /// and time range. Only includes logs that have a session_id.
    pub async fn list_sessions(
        &self,
        organization_id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<SessionSummary>, StorageError> {
        let rows = sqlx::query_as::<_, SessionSummary>(
            r#"
            SELECT
                session_id,
                COUNT(*) as request_count,
                COALESCE(SUM(tokens_in), 0)::int8 as total_tokens_in,
                COALESCE(SUM(tokens_out), 0)::int8 as total_tokens_out,
                COALESCE(SUM(cost_microcents), 0)::int8 as total_cost_microcents,
                AVG(latency_ms)::float8 as avg_latency_ms,
                COUNT(*) FILTER (WHERE status = 'success') as success_count,
                COUNT(*) FILTER (WHERE status != 'success') as error_count,
                array_agg(DISTINCT model) FILTER (WHERE model IS NOT NULL) as models,
                MIN(created_at) as first_request_at,
                MAX(created_at) as last_request_at
            FROM chat_logs
            WHERE session_id IS NOT NULL AND organization_id = $1
            GROUP BY session_id
            ORDER BY MAX(created_at) DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(organization_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }

    /// Count distinct sessions for an organization.
    pub async fn count_sessions(&self, organization_id: &str) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(DISTINCT session_id)
            FROM chat_logs
            WHERE session_id IS NOT NULL AND organization_id = $1
            "#,
        )
        .bind(organization_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.0)
    }

    /// Get all requests for a specific session, ordered chronologically.
    pub async fn get_session_requests(
        &self,
        session_id: &str,
        organization_id: &str,
    ) -> Result<Vec<ChatLog>, StorageError> {
        sqlx::query_as::<_, ChatLog>(
            r#"
            SELECT id, logid, api_key_id, workspace_id, organization_id,
                   model, provider, provider_id, route_id, is_streaming,
                   prompt_content, response_content, tools_used,
                   fallback_used, fallback_from_route_id,
                   tokens_in, tokens_out, tokens_total,
                   cost_microcents, latency_ms, ttft_ms,
                   status, status_code, error_message,
                   risk_level, risk_types, metadata,
                   trace_id, span_id, parent_span_id, session_id,
                   response_id, previous_response_id,
                   chain_hash, previous_hash, created_at
            FROM chat_logs
            WHERE session_id = $1 AND organization_id = $2
            ORDER BY created_at ASC
            LIMIT 1000
            "#,
        )
        .bind(session_id)
        .bind(organization_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Delete logs older than the specified time (for retention policy).
    ///
    /// Returns the number of deleted rows.
    pub async fn delete_before(
        &self,
        before: DateTime<Utc>,
        batch_size: i64,
    ) -> Result<u64, StorageError> {
        let result = sqlx::query(
            r#"
            DELETE FROM chat_logs
            WHERE id IN (
                SELECT id FROM chat_logs
                WHERE created_at < $1
                LIMIT $2
            )
            "#,
        )
        .bind(before)
        .bind(batch_size)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }
}

// Helper enum for dynamic query binding
enum QueryBinding {
    String(String),
    DateTime(DateTime<Utc>),
    Int(i32),
    Json(serde_json::Value),
}

// Implement FromRow for SessionSummary
impl<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> for SessionSummary {
    fn from_row(row: &'r sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self {
            session_id: row.try_get("session_id")?,
            request_count: row.try_get("request_count")?,
            total_tokens_in: row.try_get("total_tokens_in")?,
            total_tokens_out: row.try_get("total_tokens_out")?,
            total_cost_microcents: row.try_get("total_cost_microcents")?,
            avg_latency_ms: row.try_get("avg_latency_ms")?,
            success_count: row.try_get("success_count")?,
            error_count: row.try_get("error_count")?,
            models: row.try_get("models")?,
            first_request_at: row.try_get("first_request_at")?,
            last_request_at: row.try_get("last_request_at")?,
        })
    }
}

// Implement FromRow for ChatLogStats
impl<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> for ChatLogStats {
    fn from_row(row: &'r sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self {
            group_value: row.try_get("group_value")?,
            request_count: row.try_get("request_count")?,
            success_count: row.try_get("success_count")?,
            error_count: row.try_get("error_count")?,
            total_tokens_in: row.try_get("total_tokens_in")?,
            total_tokens_out: row.try_get("total_tokens_out")?,
            total_cost_microcents: row.try_get("total_cost_microcents")?,
            avg_latency_ms: row.try_get("avg_latency_ms")?,
            p95_latency_ms: row.try_get("p95_latency_ms")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chat_log_changeset_builder() {
        let entry = ChatLogChangeset::new()
            .logid("log_12345678901234567890123456789012")
            .status("success")
            .api_key_id(Some("ak_test".to_string()))
            .model(Some("gpt-4o".to_string()))
            .tokens_in(Some(100))
            .tokens_out(Some(500))
            .latency_ms(Some(1234));

        assert_eq!(
            entry.logid,
            Some("log_12345678901234567890123456789012".to_string())
        );
        assert_eq!(entry.status, Some("success".to_string()));
        assert_eq!(entry.api_key_id, Some(Some("ak_test".to_string())));
        assert_eq!(entry.model, Some(Some("gpt-4o".to_string())));
        assert_eq!(entry.tokens_in, Some(Some(100)));
        assert_eq!(entry.tokens_out, Some(Some(500)));
        assert_eq!(entry.latency_ms, Some(Some(1234)));
    }

    #[test]
    fn test_chat_log_changeset_all_fields() {
        let entry = ChatLogChangeset::new()
            .logid("log_45678901234567890123456789012345")
            .status("error")
            .api_key_id(Some("ak_prod".to_string()))
            .organization_id(Some("org_123".to_string()))
            .workspace_id(Some("ws_456".to_string()))
            .model(Some("claude-3-opus".to_string()))
            .provider(Some("anthropic".to_string()))
            .route_id(Some("rt_xyz".to_string()))
            .is_streaming(Some(true))
            .tokens_in(Some(200))
            .tokens_out(Some(1000))
            .cost_microcents(Some(5000))
            .latency_ms(Some(2500))
            .ttft_ms(Some(150))
            .status_code(Some(500))
            .error_message(Some("Internal server error".to_string()))
            .risk_level(Some("high".to_string()))
            .risk_types(Some(vec![
                "pii_detected".to_string(),
                "injection_detected".to_string(),
            ]));

        assert_eq!(
            entry.logid,
            Some("log_45678901234567890123456789012345".to_string())
        );
        assert_eq!(entry.status, Some("error".to_string()));
        assert_eq!(entry.organization_id, Some(Some("org_123".to_string())));
        assert_eq!(entry.workspace_id, Some(Some("ws_456".to_string())));
        assert_eq!(entry.provider, Some(Some("anthropic".to_string())));
        assert_eq!(entry.route_id, Some(Some("rt_xyz".to_string())));
        assert_eq!(entry.is_streaming, Some(Some(true)));
        assert_eq!(entry.cost_microcents, Some(Some(5000)));
        assert_eq!(entry.ttft_ms, Some(Some(150)));
        assert_eq!(entry.status_code, Some(Some(500)));
        assert_eq!(
            entry.error_message,
            Some(Some("Internal server error".to_string()))
        );
        assert_eq!(entry.risk_level, Some(Some("high".to_string())));
        assert_eq!(
            entry.risk_types,
            Some(Some(vec![
                "pii_detected".to_string(),
                "injection_detected".to_string()
            ]))
        );
    }

    #[test]
    fn test_chat_log_changeset_minimal() {
        // Test minimum required fields only
        let entry = ChatLogChangeset::new()
            .logid("log_min1234567890123456789012345678")
            .status("success");

        assert_eq!(
            entry.logid,
            Some("log_min1234567890123456789012345678".to_string())
        );
        assert_eq!(entry.status, Some("success".to_string()));
        assert!(entry.api_key_id.is_none());
        assert!(entry.organization_id.is_none());
        assert!(entry.workspace_id.is_none());
        assert!(entry.model.is_none());
        assert!(entry.provider.is_none());
        assert!(entry.route_id.is_none());
        assert!(entry.is_streaming.is_none());
        assert!(entry.tokens_in.is_none());
        assert!(entry.tokens_out.is_none());
        assert!(entry.cost_microcents.is_none());
        assert!(entry.latency_ms.is_none());
        assert!(entry.ttft_ms.is_none());
        assert!(entry.status_code.is_none());
        assert!(entry.error_message.is_none());
        assert!(entry.risk_level.is_none());
        assert!(entry.risk_types.is_none());
    }

    #[test]
    fn test_chat_log_query_defaults() {
        let query = ChatLogQuery::default();

        assert!(query.api_key_id.is_none());
        assert!(query.organization_id.is_none());
        assert!(query.model.is_none());
        assert!(query.provider.is_none());
        assert!(query.status.is_none());
        assert!(query.risk_level.is_none());
        assert!(query.start_time.is_none());
        assert!(query.end_time.is_none());
        assert!(query.min_tokens.is_none());
        assert!(query.max_tokens.is_none());
        assert!(query.limit.is_none());
        assert!(query.offset.is_none());
        assert!(query.order.is_none());
    }

    #[test]
    fn test_chat_log_query_with_all_filters() {
        use chrono::TimeZone;

        let start = Utc.with_ymd_and_hms(2024, 12, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 12, 31, 23, 59, 59).unwrap();

        let query = ChatLogQuery {
            logid: None,
            api_key_id: Some("ak_test".to_string()),
            organization_id: Some("org_123".to_string()),
            workspace_id: Some("ws_789".to_string()),
            route_id: Some("rt_abc".to_string()),
            model: Some("gpt-4o".to_string()),
            provider: Some("openai".to_string()),
            status: Some("success".to_string()),
            risk_level: Some("low".to_string()),
            start_time: Some(start),
            end_time: Some(end),
            min_tokens: Some(100),
            max_tokens: Some(10000),
            limit: Some(50),
            offset: Some(10),
            order: Some("asc".to_string()),
            user: None,
            metadata_key: None,
            metadata_filter: None,
            trace_id: None,
            session_id: None,
        };

        assert_eq!(query.api_key_id, Some("ak_test".to_string()));
        assert_eq!(query.organization_id, Some("org_123".to_string()));
        assert_eq!(query.model, Some("gpt-4o".to_string()));
        assert_eq!(query.provider, Some("openai".to_string()));
        assert_eq!(query.status, Some("success".to_string()));
        assert_eq!(query.risk_level, Some("low".to_string()));
        assert_eq!(query.start_time, Some(start));
        assert_eq!(query.end_time, Some(end));
        assert_eq!(query.min_tokens, Some(100));
        assert_eq!(query.max_tokens, Some(10000));
        assert_eq!(query.limit, Some(50));
        assert_eq!(query.offset, Some(10));
        assert_eq!(query.order, Some("asc".to_string()));
    }

    #[test]
    fn test_stats_group_by_variants() {
        // Verify all variants exist and are distinct
        let model = StatsGroupBy::Model;
        let provider = StatsGroupBy::Provider;
        let status = StatsGroupBy::Status;
        let hour = StatsGroupBy::Hour;
        let day = StatsGroupBy::Day;

        assert_ne!(model, provider);
        assert_ne!(provider, status);
        assert_ne!(status, hour);
        assert_ne!(hour, day);
    }

    #[test]
    fn test_chat_log_stats_default_values() {
        let stats = ChatLogStats {
            group_value: Some("gpt-4o".to_string()),
            request_count: 1000,
            success_count: 950,
            error_count: 50,
            total_tokens_in: 500000,
            total_tokens_out: 1000000,
            total_cost_microcents: 5000000, // $5.00
            avg_latency_ms: Some(1234.5),
            p95_latency_ms: Some(2500),
        };

        assert_eq!(stats.group_value, Some("gpt-4o".to_string()));
        assert_eq!(stats.request_count, 1000);
        assert_eq!(stats.success_count, 950);
        assert_eq!(stats.error_count, 50);
        assert_eq!(stats.success_count + stats.error_count, stats.request_count);
        assert_eq!(stats.total_tokens_in, 500000);
        assert_eq!(stats.total_tokens_out, 1000000);
        assert_eq!(stats.total_cost_microcents, 5000000);

        // Convert microcents to USD
        let cost_usd = stats.total_cost_microcents as f64 / 1_000_000.0;
        assert!((cost_usd - 5.0).abs() < f64::EPSILON);
    }
}
