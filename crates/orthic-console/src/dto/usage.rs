//! Usage statistics DTOs.
//!
//! Request/response structures for the usage API endpoints.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::service::{
    ApiKeyUsage, EndpointUsage, ModelUsage, PaginatedApiKeyUsage, PaginatedEndpointUsage,
    UsageDataPoint, UsageOverview,
};

/// Query parameters for usage API endpoints.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageQueryParams {
    /// Start date for the time range (ISO 8601).
    pub start_date: Option<DateTime<Utc>>,
    /// End date for the time range (ISO 8601).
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

/// Query parameters for time-series data.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSeriesQueryParams {
    /// Start date for the time range (ISO 8601).
    pub start_date: Option<DateTime<Utc>>,
    /// End date for the time range (ISO 8601).
    pub end_date: Option<DateTime<Utc>>,
    /// Filter by endpoint ID.
    pub endpoint_id: Option<String>,
    /// Filter by API key ID.
    pub api_key_id: Option<String>,
    /// Filter by model name.
    pub model: Option<String>,
    /// Time bucket size: "hour", "day", "week", or "month".
    #[serde(default = "default_bucket_size")]
    pub bucket_size: String,
}

fn default_bucket_size() -> String {
    "day".to_string()
}

/// Query parameters for realtime usage.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeQueryParams {
    /// Period: "hour" or "day".
    #[serde(default = "default_period")]
    pub period: String,
}

fn default_period() -> String {
    "hour".to_string()
}

/// Usage overview response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageOverviewResponse {
    /// Total number of requests.
    pub total_requests: i64,
    /// Number of successful requests.
    pub successful_requests: i64,
    /// Number of failed requests.
    pub failed_requests: i64,
    /// Success rate as percentage (0-100).
    pub success_rate: f64,
    /// Total input tokens.
    pub total_input_tokens: i64,
    /// Total output tokens.
    pub total_output_tokens: i64,
    /// Total tokens (input + output).
    pub total_tokens: i64,
    /// Total cost in micro-cents.
    pub total_cost: i64,
    /// Total cost formatted as string with currency.
    pub total_cost_formatted: String,
    /// Average latency in milliseconds.
    pub avg_latency_ms: Option<f64>,
}

impl From<UsageOverview> for UsageOverviewResponse {
    fn from(u: UsageOverview) -> Self {
        let success_rate = if u.total_requests > 0 {
            (u.successful_requests as f64 / u.total_requests as f64) * 100.0
        } else {
            100.0
        };

        // Format cost: micro-cents to dollars
        let cost_dollars = u.total_cost as f64 / 100_000_000.0;
        let total_cost_formatted = format!("${:.4}", cost_dollars);

        UsageOverviewResponse {
            total_requests: u.total_requests,
            successful_requests: u.successful_requests,
            failed_requests: u.failed_requests,
            success_rate,
            total_input_tokens: u.total_input_tokens,
            total_output_tokens: u.total_output_tokens,
            total_tokens: u.total_tokens,
            total_cost: u.total_cost,
            total_cost_formatted,
            avg_latency_ms: u.avg_latency_ms,
        }
    }
}

/// Endpoint usage response item.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointUsageResponse {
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
    /// Total cost in micro-cents.
    pub total_cost: i64,
    /// Total cost formatted.
    pub total_cost_formatted: String,
    /// Average latency in milliseconds.
    pub avg_latency_ms: Option<f64>,
}

impl From<EndpointUsage> for EndpointUsageResponse {
    fn from(u: EndpointUsage) -> Self {
        let cost_dollars = u.total_cost as f64 / 100_000_000.0;
        EndpointUsageResponse {
            endpoint_id: u.endpoint_id,
            request_count: u.request_count,
            input_tokens: u.input_tokens,
            output_tokens: u.output_tokens,
            total_tokens: u.total_tokens,
            total_cost: u.total_cost,
            total_cost_formatted: format!("${:.4}", cost_dollars),
            avg_latency_ms: u.avg_latency_ms,
        }
    }
}

/// Paginated endpoint usage response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointUsageListResponse {
    /// List of endpoint usage items.
    pub items: Vec<EndpointUsageResponse>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

impl From<PaginatedEndpointUsage> for EndpointUsageListResponse {
    fn from(p: PaginatedEndpointUsage) -> Self {
        EndpointUsageListResponse {
            items: p
                .items
                .into_iter()
                .map(EndpointUsageResponse::from)
                .collect(),
            total: p.total,
            page: p.page,
            per_page: p.per_page,
            total_pages: p.total_pages,
        }
    }
}

/// API key usage response item.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyUsageResponse {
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
    /// Total cost in micro-cents.
    pub total_cost: i64,
    /// Total cost formatted.
    pub total_cost_formatted: String,
    /// Average latency in milliseconds.
    pub avg_latency_ms: Option<f64>,
}

impl From<ApiKeyUsage> for ApiKeyUsageResponse {
    fn from(u: ApiKeyUsage) -> Self {
        let cost_dollars = u.total_cost as f64 / 100_000_000.0;
        ApiKeyUsageResponse {
            api_key_id: u.api_key_id,
            request_count: u.request_count,
            input_tokens: u.input_tokens,
            output_tokens: u.output_tokens,
            total_tokens: u.total_tokens,
            total_cost: u.total_cost,
            total_cost_formatted: format!("${:.4}", cost_dollars),
            avg_latency_ms: u.avg_latency_ms,
        }
    }
}

/// Paginated API key usage response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyUsageListResponse {
    /// List of API key usage items.
    pub items: Vec<ApiKeyUsageResponse>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

impl From<PaginatedApiKeyUsage> for ApiKeyUsageListResponse {
    fn from(p: PaginatedApiKeyUsage) -> Self {
        ApiKeyUsageListResponse {
            items: p.items.into_iter().map(ApiKeyUsageResponse::from).collect(),
            total: p.total,
            page: p.page,
            per_page: p.per_page,
            total_pages: p.total_pages,
        }
    }
}

/// Model usage response item.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsageResponse {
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
    /// Total cost in micro-cents.
    pub total_cost: i64,
    /// Total cost formatted.
    pub total_cost_formatted: String,
    /// Average latency in milliseconds.
    pub avg_latency_ms: Option<f64>,
}

impl From<ModelUsage> for ModelUsageResponse {
    fn from(u: ModelUsage) -> Self {
        let cost_dollars = u.total_cost as f64 / 100_000_000.0;
        ModelUsageResponse {
            model: u.model,
            request_count: u.request_count,
            input_tokens: u.input_tokens,
            output_tokens: u.output_tokens,
            total_tokens: u.total_tokens,
            total_cost: u.total_cost,
            total_cost_formatted: format!("${:.4}", cost_dollars),
            avg_latency_ms: u.avg_latency_ms,
        }
    }
}

/// Model usage list response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsageListResponse {
    /// List of model usage items.
    pub items: Vec<ModelUsageResponse>,
}

/// Time-series data point response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDataPointResponse {
    /// Time bucket.
    pub time_bucket: DateTime<Utc>,
    /// Number of requests.
    pub request_count: i64,
    /// Total input tokens.
    pub input_tokens: i64,
    /// Total output tokens.
    pub output_tokens: i64,
    /// Total cost in micro-cents.
    pub total_cost: i64,
}

impl From<UsageDataPoint> for UsageDataPointResponse {
    fn from(d: UsageDataPoint) -> Self {
        UsageDataPointResponse {
            time_bucket: d.time_bucket,
            request_count: d.request_count,
            input_tokens: d.input_tokens,
            output_tokens: d.output_tokens,
            total_cost: d.total_cost,
        }
    }
}

/// Time-series response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSeriesResponse {
    /// List of data points.
    pub data: Vec<UsageDataPointResponse>,
    /// Bucket size used.
    pub bucket_size: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_usage_overview_response_conversion() {
        let overview = UsageOverview {
            total_requests: 100,
            successful_requests: 95,
            failed_requests: 5,
            total_input_tokens: 10000,
            total_output_tokens: 5000,
            total_tokens: 15000,
            total_cost: 100_000_000, // 1 dollar in micro-cents
            avg_latency_ms: Some(150.5),
        };

        let response = UsageOverviewResponse::from(overview);
        assert_eq!(response.total_requests, 100);
        assert_eq!(response.success_rate, 95.0);
        assert_eq!(response.total_cost_formatted, "$1.0000");
    }

    #[test]
    fn test_default_bucket_size() {
        assert_eq!(default_bucket_size(), "day");
    }

    #[test]
    fn test_default_period() {
        assert_eq!(default_period(), "hour");
    }
}
