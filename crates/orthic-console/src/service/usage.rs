//! Usage statistics service.
//!
//! Provides business logic for usage statistics:
//! - Get usage overview (total requests, tokens, costs)
//! - Get usage by endpoint
//! - Get usage by API key
//! - Query usage with time range filters

use chrono::{DateTime, Utc};
use orthic_storage::Store;
use sqlx::FromRow;

use crate::error::{ConsoleError, ConsoleResult};

/// Query parameters for usage statistics.
#[derive(Debug, Clone, Default)]
pub struct UsageQuery {
    /// Start date for the time range (inclusive).
    pub start_date: Option<DateTime<Utc>>,
    /// End date for the time range (inclusive).
    pub end_date: Option<DateTime<Utc>>,
    /// Filter by endpoint ID.
    pub endpoint_id: Option<String>,
    /// Filter by API key ID.
    pub api_key_id: Option<String>,
    /// Filter by model name.
    pub model: Option<String>,
    /// Pagination: page number (1-based).
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
}

/// Usage overview statistics.
#[derive(Debug, Clone)]
pub struct UsageOverview {
    /// Total number of requests.
    pub total_requests: i64,
    /// Number of successful requests.
    pub successful_requests: i64,
    /// Number of failed requests.
    pub failed_requests: i64,
    /// Total input tokens.
    pub total_input_tokens: i64,
    /// Total output tokens.
    pub total_output_tokens: i64,
    /// Total tokens (input + output).
    pub total_tokens: i64,
    /// Total cost in micro-cents (1/1,000,000 of a cent).
    pub total_cost: i64,
    /// Average latency in milliseconds.
    pub avg_latency_ms: Option<f64>,
}

/// Usage statistics grouped by endpoint.
#[derive(Debug, Clone, FromRow)]
pub struct EndpointUsage {
    /// Endpoint ID.
    pub endpoint_id: String,
    /// Number of requests.
    pub request_count: i64,
    /// Total input tokens.
    pub input_tokens: i64,
    /// Total output tokens.
    pub output_tokens: i64,
    /// Total tokens.
    pub total_tokens: i64,
    /// Total cost.
    pub total_cost: i64,
    /// Average latency.
    pub avg_latency_ms: Option<f64>,
}

/// Usage statistics grouped by API key.
#[derive(Debug, Clone, FromRow)]
pub struct ApiKeyUsage {
    /// API key ID.
    pub api_key_id: String,
    /// Number of requests.
    pub request_count: i64,
    /// Total input tokens.
    pub input_tokens: i64,
    /// Total output tokens.
    pub output_tokens: i64,
    /// Total tokens.
    pub total_tokens: i64,
    /// Total cost.
    pub total_cost: i64,
    /// Average latency.
    pub avg_latency_ms: Option<f64>,
}

/// Usage statistics grouped by model.
#[derive(Debug, Clone, FromRow)]
pub struct ModelUsage {
    /// Model name.
    pub model: String,
    /// Number of requests.
    pub request_count: i64,
    /// Total input tokens.
    pub input_tokens: i64,
    /// Total output tokens.
    pub output_tokens: i64,
    /// Total tokens.
    pub total_tokens: i64,
    /// Total cost.
    pub total_cost: i64,
    /// Average latency.
    pub avg_latency_ms: Option<f64>,
}

/// Time-series usage data point.
#[derive(Debug, Clone, FromRow)]
pub struct UsageDataPoint {
    /// Time bucket.
    pub time_bucket: DateTime<Utc>,
    /// Number of requests.
    pub request_count: i64,
    /// Total input tokens.
    pub input_tokens: i64,
    /// Total output tokens.
    pub output_tokens: i64,
    /// Total cost.
    pub total_cost: i64,
}

/// Paginated usage by endpoint.
#[derive(Debug, Clone)]
pub struct PaginatedEndpointUsage {
    /// List of endpoint usage.
    pub items: Vec<EndpointUsage>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

/// Paginated usage by API key.
#[derive(Debug, Clone)]
pub struct PaginatedApiKeyUsage {
    /// List of API key usage.
    pub items: Vec<ApiKeyUsage>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

/// Usage statistics service.
#[derive(Clone)]
pub struct UsageService {
    store: Store,
}

impl UsageService {
    /// Create a new Usage service.
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Get usage overview for an owner.
    ///
    /// Returns aggregated statistics for all usage records.
    pub async fn get_overview(
        &self,
        owner_id: &str,
        query: &UsageQuery,
    ) -> ConsoleResult<UsageOverview> {
        // Internal struct for query result
        #[derive(FromRow)]
        struct OverviewRow {
            total_requests: Option<i64>,
            successful_requests: Option<i64>,
            failed_requests: Option<i64>,
            total_input_tokens: Option<i64>,
            total_output_tokens: Option<i64>,
            total_tokens: Option<i64>,
            total_cost: Option<i64>,
            avg_latency_ms: Option<f64>,
        }

        let mut sql = String::from(
            r#"
            SELECT
                COUNT(*) as total_requests,
                COUNT(*) FILTER (WHERE status = 'success') as successful_requests,
                COUNT(*) FILTER (WHERE status != 'success') as failed_requests,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as total_input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as total_output_tokens,
                COALESCE(SUM(total_tokens)::BIGINT, 0) as total_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                AVG(latency_ms) as avg_latency_ms
            FROM usage_records
            WHERE owner_id = $1
            "#,
        );

        let mut param_idx = 2u32;

        if query.start_date.is_some() {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            param_idx += 1;
        }
        if query.end_date.is_some() {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            param_idx += 1;
        }
        if query.endpoint_id.is_some() {
            sql.push_str(&format!(" AND endpoint_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.api_key_id.is_some() {
            sql.push_str(&format!(" AND api_key_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.model.is_some() {
            sql.push_str(&format!(" AND model = ${param_idx}"));
        }

        let mut q = sqlx::query_as::<_, OverviewRow>(&sql).bind(owner_id);

        if let Some(ref start_date) = query.start_date {
            q = q.bind(start_date);
        }
        if let Some(ref end_date) = query.end_date {
            q = q.bind(end_date);
        }
        if let Some(ref endpoint_id) = query.endpoint_id {
            q = q.bind(endpoint_id);
        }
        if let Some(ref api_key_id) = query.api_key_id {
            q = q.bind(api_key_id);
        }
        if let Some(ref model) = query.model {
            q = q.bind(model);
        }

        let row = q
            .fetch_one(self.store.pool())
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(UsageOverview {
            total_requests: row.total_requests.unwrap_or(0),
            successful_requests: row.successful_requests.unwrap_or(0),
            failed_requests: row.failed_requests.unwrap_or(0),
            total_input_tokens: row.total_input_tokens.unwrap_or(0),
            total_output_tokens: row.total_output_tokens.unwrap_or(0),
            total_tokens: row.total_tokens.unwrap_or(0),
            total_cost: row.total_cost.unwrap_or(0),
            avg_latency_ms: row.avg_latency_ms,
        })
    }

    /// Get usage statistics grouped by endpoint.
    pub async fn get_by_endpoint(
        &self,
        owner_id: &str,
        query: &UsageQuery,
    ) -> ConsoleResult<PaginatedEndpointUsage> {
        let mut sql = String::from(
            r#"
            SELECT
                endpoint_id,
                COUNT(*) as request_count,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as output_tokens,
                COALESCE(SUM(total_tokens)::BIGINT, 0) as total_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                AVG(latency_ms) as avg_latency_ms
            FROM usage_records
            WHERE owner_id = $1
            "#,
        );

        let mut param_idx = 2u32;

        if query.start_date.is_some() {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            param_idx += 1;
        }
        if query.end_date.is_some() {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            param_idx += 1;
        }
        if query.api_key_id.is_some() {
            sql.push_str(&format!(" AND api_key_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.model.is_some() {
            sql.push_str(&format!(" AND model = ${param_idx}"));
        }

        sql.push_str(
            r#"
            GROUP BY endpoint_id
            ORDER BY request_count DESC
            "#,
        );

        let mut q = sqlx::query_as::<_, EndpointUsage>(&sql).bind(owner_id);

        if let Some(ref start_date) = query.start_date {
            q = q.bind(start_date);
        }
        if let Some(ref end_date) = query.end_date {
            q = q.bind(end_date);
        }
        if let Some(ref api_key_id) = query.api_key_id {
            q = q.bind(api_key_id);
        }
        if let Some(ref model) = query.model {
            q = q.bind(model);
        }

        let all_items: Vec<EndpointUsage> = q
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        // Apply pagination in memory
        let total = all_items.len();
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<EndpointUsage> = all_items
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedEndpointUsage {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get usage statistics grouped by API key.
    pub async fn get_by_api_key(
        &self,
        owner_id: &str,
        query: &UsageQuery,
    ) -> ConsoleResult<PaginatedApiKeyUsage> {
        let mut sql = String::from(
            r#"
            SELECT
                api_key_id,
                COUNT(*) as request_count,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as output_tokens,
                COALESCE(SUM(total_tokens)::BIGINT, 0) as total_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                AVG(latency_ms) as avg_latency_ms
            FROM usage_records
            WHERE owner_id = $1
            "#,
        );

        let mut param_idx = 2u32;

        if query.start_date.is_some() {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            param_idx += 1;
        }
        if query.end_date.is_some() {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            param_idx += 1;
        }
        if query.endpoint_id.is_some() {
            sql.push_str(&format!(" AND endpoint_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.model.is_some() {
            sql.push_str(&format!(" AND model = ${param_idx}"));
        }

        sql.push_str(
            r#"
            GROUP BY api_key_id
            ORDER BY request_count DESC
            "#,
        );

        let mut q = sqlx::query_as::<_, ApiKeyUsage>(&sql).bind(owner_id);

        if let Some(ref start_date) = query.start_date {
            q = q.bind(start_date);
        }
        if let Some(ref end_date) = query.end_date {
            q = q.bind(end_date);
        }
        if let Some(ref endpoint_id) = query.endpoint_id {
            q = q.bind(endpoint_id);
        }
        if let Some(ref model) = query.model {
            q = q.bind(model);
        }

        let all_items: Vec<ApiKeyUsage> = q
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        // Apply pagination in memory
        let total = all_items.len();
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<ApiKeyUsage> = all_items
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedApiKeyUsage {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get usage statistics grouped by model.
    pub async fn get_by_model(
        &self,
        owner_id: &str,
        query: &UsageQuery,
    ) -> ConsoleResult<Vec<ModelUsage>> {
        let mut sql = String::from(
            r#"
            SELECT
                model,
                COUNT(*) as request_count,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as output_tokens,
                COALESCE(SUM(total_tokens)::BIGINT, 0) as total_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                AVG(latency_ms) as avg_latency_ms
            FROM usage_records
            WHERE owner_id = $1
            "#,
        );

        let mut param_idx = 2u32;

        if query.start_date.is_some() {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            param_idx += 1;
        }
        if query.end_date.is_some() {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            param_idx += 1;
        }
        if query.endpoint_id.is_some() {
            sql.push_str(&format!(" AND endpoint_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.api_key_id.is_some() {
            sql.push_str(&format!(" AND api_key_id = ${param_idx}"));
        }

        sql.push_str(
            r#"
            GROUP BY model
            ORDER BY request_count DESC
            "#,
        );

        let mut q = sqlx::query_as::<_, ModelUsage>(&sql).bind(owner_id);

        if let Some(ref start_date) = query.start_date {
            q = q.bind(start_date);
        }
        if let Some(ref end_date) = query.end_date {
            q = q.bind(end_date);
        }
        if let Some(ref endpoint_id) = query.endpoint_id {
            q = q.bind(endpoint_id);
        }
        if let Some(ref api_key_id) = query.api_key_id {
            q = q.bind(api_key_id);
        }

        let items = q
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(items)
    }

    /// Get time-series usage data.
    ///
    /// Returns usage aggregated by time buckets (hour by default).
    pub async fn get_time_series(
        &self,
        owner_id: &str,
        query: &UsageQuery,
        bucket_size: &str, // "hour", "day", "week", "month"
    ) -> ConsoleResult<Vec<UsageDataPoint>> {
        let time_bucket_expr = match bucket_size {
            "hour" => "date_trunc('hour', created_at)",
            "day" => "date_trunc('day', created_at)",
            "week" => "date_trunc('week', created_at)",
            "month" => "date_trunc('month', created_at)",
            _ => "date_trunc('day', created_at)",
        };

        let mut sql = format!(
            r#"
            SELECT
                {time_bucket_expr} as time_bucket,
                COUNT(*) as request_count,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as output_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost
            FROM usage_records
            WHERE owner_id = $1
            "#
        );

        let mut param_idx = 2u32;

        if query.start_date.is_some() {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            param_idx += 1;
        }
        if query.end_date.is_some() {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            param_idx += 1;
        }
        if query.endpoint_id.is_some() {
            sql.push_str(&format!(" AND endpoint_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.api_key_id.is_some() {
            sql.push_str(&format!(" AND api_key_id = ${param_idx}"));
            param_idx += 1;
        }
        if query.model.is_some() {
            sql.push_str(&format!(" AND model = ${param_idx}"));
        }

        sql.push_str(&format!(
            r#"
            GROUP BY {time_bucket_expr}
            ORDER BY time_bucket ASC
            "#
        ));

        let mut q = sqlx::query_as::<_, UsageDataPoint>(&sql).bind(owner_id);

        if let Some(ref start_date) = query.start_date {
            q = q.bind(start_date);
        }
        if let Some(ref end_date) = query.end_date {
            q = q.bind(end_date);
        }
        if let Some(ref endpoint_id) = query.endpoint_id {
            q = q.bind(endpoint_id);
        }
        if let Some(ref api_key_id) = query.api_key_id {
            q = q.bind(api_key_id);
        }
        if let Some(ref model) = query.model {
            q = q.bind(model);
        }

        let items = q
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(items)
    }

    /// Get real-time usage for the current period (today or this hour).
    pub async fn get_realtime(
        &self,
        owner_id: &str,
        period: &str, // "hour" or "day"
    ) -> ConsoleResult<UsageOverview> {
        let time_filter = match period {
            "hour" => "created_at >= date_trunc('hour', NOW())",
            "day" => "created_at >= date_trunc('day', NOW())",
            _ => "created_at >= date_trunc('hour', NOW())",
        };

        #[derive(FromRow)]
        struct OverviewRow {
            total_requests: Option<i64>,
            successful_requests: Option<i64>,
            failed_requests: Option<i64>,
            total_input_tokens: Option<i64>,
            total_output_tokens: Option<i64>,
            total_tokens: Option<i64>,
            total_cost: Option<i64>,
            avg_latency_ms: Option<f64>,
        }

        let sql = format!(
            r#"
            SELECT
                COUNT(*) as total_requests,
                COUNT(*) FILTER (WHERE status = 'success') as successful_requests,
                COUNT(*) FILTER (WHERE status != 'success') as failed_requests,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as total_input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as total_output_tokens,
                COALESCE(SUM(total_tokens)::BIGINT, 0) as total_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                AVG(latency_ms) as avg_latency_ms
            FROM usage_records
            WHERE owner_id = $1 AND {time_filter}
            "#
        );

        let row = sqlx::query_as::<_, OverviewRow>(&sql)
            .bind(owner_id)
            .fetch_one(self.store.pool())
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(UsageOverview {
            total_requests: row.total_requests.unwrap_or(0),
            successful_requests: row.successful_requests.unwrap_or(0),
            failed_requests: row.failed_requests.unwrap_or(0),
            total_input_tokens: row.total_input_tokens.unwrap_or(0),
            total_output_tokens: row.total_output_tokens.unwrap_or(0),
            total_tokens: row.total_tokens.unwrap_or(0),
            total_cost: row.total_cost.unwrap_or(0),
            avg_latency_ms: row.avg_latency_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_usage_query_defaults() {
        let query = UsageQuery::default();
        assert!(query.start_date.is_none());
        assert!(query.end_date.is_none());
        assert!(query.endpoint_id.is_none());
        assert!(query.api_key_id.is_none());
        assert!(query.model.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }
}
