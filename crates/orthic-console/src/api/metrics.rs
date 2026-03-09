//! Metrics API - VictoriaMetrics query proxy
//!
//! Provides unified metrics query API that proxies to VictoriaMetrics.
//! Supports both single queries and batch queries for dashboard efficiency.
//! Uses smart PromQL generation based on metric types (Counter, Gauge, Histogram).
//!
//! See: docs/design/metrics-dashboard-v2.md

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use orthic_telemetry::warn_;

use crate::error::ConsoleError;
use crate::service::{MetricCategory, MetricInfo, MetricRegistry, PromQLBuilder};
use crate::state::AppState;

/// Global metric registry with all known orthic_gateway metrics
static METRIC_REGISTRY: LazyLock<Arc<MetricRegistry>> =
    LazyLock::new(|| Arc::new(MetricRegistry::from_catalog()));

/// Create metrics routes
pub fn metrics_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/metrics/registry", get(get_metrics_registry))
        .route("/metrics/query", post(query_metrics))
        .route("/metrics/batch", post(batch_query_metrics))
        .route("/metrics/query_range", post(query_range_metrics))
        .route("/metrics/labels", get(list_labels))
        .route("/metrics/label/{label_name}/values", get(list_label_values))
        .route("/metrics/promql", post(query_promql))
}

// ==================== Registry Types ====================

/// Response for GET /metrics/registry
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MetricsRegistryResponse {
    /// Total number of metrics
    pub total: usize,
    /// All registered metrics with metadata
    pub metrics: Vec<MetricInfo>,
    /// Available categories
    pub categories: Vec<CategoryInfo>,
    /// Available aggregations per metric type
    pub aggregations: AggregationsInfo,
}

/// Category info for UI grouping
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CategoryInfo {
    pub id: MetricCategory,
    pub name: String,
    pub count: usize,
}

/// Available aggregations per metric type
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AggregationsInfo {
    pub counter: Vec<AggregationOption>,
    pub gauge: Vec<AggregationOption>,
    pub histogram: Vec<AggregationOption>,
}

/// Single aggregation option
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AggregationOption {
    pub value: String,
    pub label: String,
    pub description: String,
}

impl Default for AggregationsInfo {
    fn default() -> Self {
        Self {
            counter: vec![
                AggregationOption {
                    value: "rate".into(),
                    label: "Rate".into(),
                    description: "Per-second rate of change".into(),
                },
                AggregationOption {
                    value: "increase".into(),
                    label: "Increase".into(),
                    description: "Total increase over time range".into(),
                },
                AggregationOption {
                    value: "sum".into(),
                    label: "Sum".into(),
                    description: "Sum of all values".into(),
                },
            ],
            gauge: vec![
                AggregationOption {
                    value: "avg".into(),
                    label: "Average".into(),
                    description: "Average value over time".into(),
                },
                AggregationOption {
                    value: "max".into(),
                    label: "Maximum".into(),
                    description: "Maximum value".into(),
                },
                AggregationOption {
                    value: "min".into(),
                    label: "Minimum".into(),
                    description: "Minimum value".into(),
                },
                AggregationOption {
                    value: "sum".into(),
                    label: "Sum".into(),
                    description: "Sum of all values".into(),
                },
            ],
            histogram: vec![
                AggregationOption {
                    value: "p50".into(),
                    label: "P50 (Median)".into(),
                    description: "50th percentile".into(),
                },
                AggregationOption {
                    value: "p90".into(),
                    label: "P90".into(),
                    description: "90th percentile".into(),
                },
                AggregationOption {
                    value: "p95".into(),
                    label: "P95".into(),
                    description: "95th percentile".into(),
                },
                AggregationOption {
                    value: "p99".into(),
                    label: "P99".into(),
                    description: "99th percentile".into(),
                },
                AggregationOption {
                    value: "avg".into(),
                    label: "Average".into(),
                    description: "Average value".into(),
                },
            ],
        }
    }
}

// ==================== Request/Response Types ====================

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MetricsQueryRequest {
    pub metric: String,
    pub aggregation: String,
    #[serde(default)]
    pub distinct_by: Option<String>,
    #[serde(default)]
    pub group_by: Option<Vec<String>>,
    #[serde(default)]
    pub filters: Option<HashMap<String, FilterValue>>,
    pub time_range: TimeRange,
    #[serde(default)]
    pub step: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub order_by: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(untagged)]
pub enum FilterValue {
    Single(String),
    Multiple(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TimeRange {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MetricsQueryResponse {
    pub meta: QueryMeta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Vec<MetricResult>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<Vec<MetricSeries>>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct QueryMeta {
    pub metric: String,
    pub aggregation: String,
    pub group_by: Vec<String>,
    pub time_range: TimeRange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    pub executed_at: String,
    pub duration_ms: u64,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MetricResult {
    pub labels: HashMap<String, String>,
    pub value: f64,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MetricSeries {
    pub labels: HashMap<String, String>,
    pub values: Vec<(i64, f64)>,
}

// Batch query types
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BatchMetricsQueryRequest {
    pub queries: Vec<BatchQueryItem>,
    #[serde(default)]
    pub default_time_range: Option<TimeRange>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BatchQueryItem {
    pub id: String,
    pub query: MetricsQueryRequest,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BatchMetricsQueryResponse {
    pub results: Vec<BatchQueryResult>,
    pub meta: BatchMetricsMeta,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BatchQueryResult {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response: Option<MetricsQueryResponse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BatchMetricsMeta {
    pub total_queries: usize,
    pub successful: usize,
    pub failed: usize,
    pub total_duration_ms: u64,
}

/// Raw PromQL query request
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PromQLQueryRequest {
    pub query: String,
    pub time_range: TimeRange,
    #[serde(default)]
    pub step: Option<String>,
}

// ==================== VictoriaMetrics Response Types ====================

#[derive(Debug, Deserialize)]
struct VmQueryResponse {
    status: String,
    data: Option<VmQueryData>,
    error: Option<String>,
    #[serde(rename = "errorType")]
    _error_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VmQueryData {
    #[serde(rename = "resultType")]
    _result_type: String,
    result: Vec<VmResult>,
}

#[derive(Debug, Deserialize)]
struct VmResult {
    metric: HashMap<String, String>,
    value: Option<(f64, String)>,       // For instant queries
    values: Option<Vec<(f64, String)>>, // For range queries
}

// ==================== Handlers ====================

/// Get the metrics registry with all available metrics
async fn get_metrics_registry() -> Result<Json<MetricsRegistryResponse>, ConsoleError> {
    let metrics = METRIC_REGISTRY.to_info_list();

    // Build category info with counts
    let mut category_counts: HashMap<MetricCategory, usize> = HashMap::new();
    for m in &metrics {
        *category_counts.entry(m.category).or_insert(0) += 1;
    }

    let categories: Vec<CategoryInfo> = [
        MetricCategory::Core,
        MetricCategory::ApiKey,
        MetricCategory::Security,
        MetricCategory::Guardrails,
        MetricCategory::Prompt,
        MetricCategory::Transform,
        MetricCategory::Cache,
        MetricCategory::Quota,
        MetricCategory::Routing,
        MetricCategory::Provider,
        MetricCategory::Logging,
        MetricCategory::System,
    ]
    .into_iter()
    .filter_map(|cat| {
        category_counts.get(&cat).map(|&count| CategoryInfo {
            id: cat,
            name: cat.display_name().to_string(),
            count,
        })
    })
    .collect();

    Ok(Json(MetricsRegistryResponse {
        total: metrics.len(),
        metrics,
        categories,
        aggregations: AggregationsInfo::default(),
    }))
}

/// Execute a single metrics query
async fn query_metrics(
    State(state): State<Arc<AppState>>,
    Json(req): Json<MetricsQueryRequest>,
) -> Result<Json<MetricsQueryResponse>, ConsoleError> {
    let start = Instant::now();

    let vm_url = state
        .config
        .victoriametrics
        .url()
        .ok_or_else(|| ConsoleError::internal("VictoriaMetrics not configured"))?;

    let response = execute_query(vm_url, &req).await?;

    let mut response = response;
    response.meta.duration_ms = start.elapsed().as_millis() as u64;

    Ok(Json(response))
}

/// Execute batch metrics queries
async fn batch_query_metrics(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BatchMetricsQueryRequest>,
) -> Result<Json<BatchMetricsQueryResponse>, ConsoleError> {
    let start = Instant::now();

    let vm_url = state
        .config
        .victoriametrics
        .url()
        .ok_or_else(|| ConsoleError::internal("VictoriaMetrics not configured"))?;

    let mut results = Vec::with_capacity(req.queries.len());
    let mut successful = 0;
    let mut failed = 0;

    for item in &req.queries {
        let mut query = item.query.clone();

        // Apply default time range if not specified
        if query.time_range.start.is_empty() {
            if let Some(ref default_tr) = req.default_time_range {
                query.time_range = default_tr.clone();
            }
        }

        match execute_query(vm_url, &query).await {
            Ok(response) => {
                successful += 1;
                results.push(BatchQueryResult {
                    id: item.id.clone(),
                    response: Some(response),
                    error: None,
                });
            }
            Err(e) => {
                failed += 1;
                results.push(BatchQueryResult {
                    id: item.id.clone(),
                    response: None,
                    error: Some(e.to_string()),
                });
            }
        }
    }

    Ok(Json(BatchMetricsQueryResponse {
        results,
        meta: BatchMetricsMeta {
            total_queries: req.queries.len(),
            successful,
            failed,
            total_duration_ms: start.elapsed().as_millis() as u64,
        },
    }))
}

/// Execute a range query (time series)
async fn query_range_metrics(
    State(state): State<Arc<AppState>>,
    Json(req): Json<MetricsQueryRequest>,
) -> Result<Json<MetricsQueryResponse>, ConsoleError> {
    let start = Instant::now();

    let vm_url = state
        .config
        .victoriametrics
        .url()
        .ok_or_else(|| ConsoleError::internal("VictoriaMetrics not configured"))?;

    // Force step to be set for range queries
    let mut req = req;
    if req.step.is_none() {
        req.step = Some("1h".to_string());
    }

    let response = execute_query(vm_url, &req).await?;

    let mut response = response;
    response.meta.duration_ms = start.elapsed().as_millis() as u64;

    Ok(Json(response))
}

#[derive(Debug, Deserialize)]
struct ListLabelsParams {
    #[serde(default)]
    start: Option<String>,
    #[serde(default)]
    end: Option<String>,
}

/// List available label names
async fn list_labels(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListLabelsParams>,
) -> Result<Json<Vec<String>>, ConsoleError> {
    let vm_url = state
        .config
        .victoriametrics
        .url()
        .ok_or_else(|| ConsoleError::internal("VictoriaMetrics not configured"))?;

    let client = Client::new();
    let mut url = format!("{}/api/v1/labels", vm_url);

    if let (Some(start), Some(end)) = (params.start, params.end) {
        url = format!("{}?start={}&end={}", url, start, end);
    }

    let response =
        client.get(&url).send().await.map_err(|e| {
            ConsoleError::internal(format!("VictoriaMetrics request failed: {}", e))
        })?;

    let vm_response: VmLabelsResponse = response
        .json()
        .await
        .map_err(|e| ConsoleError::internal(format!("Invalid VictoriaMetrics response: {}", e)))?;

    if vm_response.status != "success" {
        return Err(ConsoleError::internal(
            vm_response
                .error
                .unwrap_or_else(|| "Unknown error".to_string()),
        ));
    }

    Ok(Json(vm_response.data.unwrap_or_default()))
}

#[derive(Debug, Deserialize)]
struct VmLabelsResponse {
    status: String,
    data: Option<Vec<String>>,
    error: Option<String>,
}

/// List values for a specific label
async fn list_label_values(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(label_name): axum::extract::Path<String>,
    Query(params): Query<ListLabelsParams>,
) -> Result<Json<Vec<String>>, ConsoleError> {
    let vm_url = state
        .config
        .victoriametrics
        .url()
        .ok_or_else(|| ConsoleError::internal("VictoriaMetrics not configured"))?;

    let client = Client::new();
    let mut url = format!("{}/api/v1/label/{}/values", vm_url, label_name);

    if let (Some(start), Some(end)) = (params.start, params.end) {
        url = format!("{}?start={}&end={}", url, start, end);
    }

    let response =
        client.get(&url).send().await.map_err(|e| {
            ConsoleError::internal(format!("VictoriaMetrics request failed: {}", e))
        })?;

    let vm_response: VmLabelsResponse = response
        .json()
        .await
        .map_err(|e| ConsoleError::internal(format!("Invalid VictoriaMetrics response: {}", e)))?;

    if vm_response.status != "success" {
        return Err(ConsoleError::internal(
            vm_response
                .error
                .unwrap_or_else(|| "Unknown error".to_string()),
        ));
    }

    Ok(Json(vm_response.data.unwrap_or_default()))
}

// ==================== Query Request Clone ====================

impl MetricsQueryRequest {
    /// Clone the request
    fn clone(&self) -> Self {
        Self {
            metric: self.metric.clone(),
            aggregation: self.aggregation.clone(),
            distinct_by: self.distinct_by.clone(),
            group_by: self.group_by.clone(),
            filters: self.filters.clone(),
            time_range: self.time_range.clone(),
            step: self.step.clone(),
            limit: self.limit,
            order_by: self.order_by.clone(),
        }
    }
}

// Note: PromQL building is now handled by crate::service::PromQLBuilder
// which provides smart type-aware query generation (Counter -> rate(), Histogram -> histogram_quantile(), etc.)

/// Execute a query against VictoriaMetrics
async fn execute_query(
    vm_url: &str,
    req: &MetricsQueryRequest,
) -> Result<MetricsQueryResponse, ConsoleError> {
    let client = Client::new();

    // Build PromQL/MetricsQL query using smart type-aware builder
    let builder = PromQLBuilder::new(METRIC_REGISTRY.clone());
    let service_req = crate::service::MetricsQueryRequest {
        metric: req.metric.clone(),
        aggregation: req.aggregation.clone(),
        distinct_by: req.distinct_by.clone(),
        group_by: req.group_by.clone(),
        filters: req.filters.as_ref().map(|f| {
            f.iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        match v {
                            FilterValue::Single(s) => {
                                crate::service::FilterValue::Single(s.clone())
                            }
                            FilterValue::Multiple(m) => {
                                crate::service::FilterValue::Multiple(m.clone())
                            }
                        },
                    )
                })
                .collect()
        }),
        time_range: crate::service::TimeRange {
            start: req.time_range.start.clone(),
            end: req.time_range.end.clone(),
        },
        step: req.step.clone(),
        limit: req.limit,
        order_by: req.order_by.clone(),
    };
    let promql = builder.build(&service_req)?;

    // Determine if this is a range query (step provided) or instant query
    let is_range_query = req.step.is_some();

    // Build query based on whether step is provided
    let (endpoint, params) = if let Some(step) = req.step.as_ref() {
        (
            format!("{}/api/v1/query_range", vm_url),
            vec![
                ("query", promql.clone()),
                ("start", req.time_range.start.clone()),
                ("end", req.time_range.end.clone()),
                ("step", step.clone()),
            ],
        )
    } else {
        (
            format!("{}/api/v1/query", vm_url),
            vec![
                ("query", promql.clone()),
                ("time", req.time_range.end.clone()),
            ],
        )
    };

    let response = client
        .get(&endpoint)
        .query(&params)
        .send()
        .await
        .map_err(|e| ConsoleError::internal(format!("VictoriaMetrics request failed: {}", e)))?;

    let vm_response: VmQueryResponse = response
        .json()
        .await
        .map_err(|e| ConsoleError::internal(format!("Invalid VictoriaMetrics response: {}", e)))?;

    if vm_response.status != "success" {
        return Err(ConsoleError::internal(
            vm_response
                .error
                .unwrap_or_else(|| "Unknown error".to_string()),
        ));
    }

    let data = vm_response
        .data
        .ok_or_else(|| ConsoleError::internal("No data in response"))?;

    // Convert VictoriaMetrics response to our format
    let (result, series) = if is_range_query {
        // Range query -> series
        let series: Vec<MetricSeries> = data
            .result
            .into_iter()
            .map(|r| MetricSeries {
                labels: r.metric,
                values: r
                    .values
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(ts, val)| {
                        let value = val.parse::<f64>().unwrap_or_else(|e| {
                            warn_!(raw = %val, error = %e, "failed to parse metric value as f64");
                            0.0
                        });
                        ((ts * 1000.0) as i64, value)
                    })
                    .collect(),
            })
            .collect();
        (None, Some(series))
    } else {
        // Instant query -> result
        let result: Vec<MetricResult> = data
            .result
            .into_iter()
            .map(|r| {
                let value = r
                    .value
                    .map(|(_, v)| {
                        v.parse::<f64>().unwrap_or_else(|e| {
                            warn_!(raw = %v, error = %e, "failed to parse metric value as f64");
                            0.0
                        })
                    })
                    .unwrap_or(0.0);
                MetricResult {
                    labels: r.metric,
                    value,
                }
            })
            .collect();
        (Some(result), None)
    };

    Ok(MetricsQueryResponse {
        meta: QueryMeta {
            metric: req.metric.clone(),
            aggregation: req.aggregation.clone(),
            group_by: req.group_by.clone().unwrap_or_default(),
            time_range: req.time_range.clone(),
            step: req.step.clone(),
            executed_at: chrono::Utc::now().to_rfc3339(),
            duration_ms: 0, // Will be set by caller
        },
        result,
        series,
    })
}

/// Execute a raw PromQL query against VictoriaMetrics
async fn query_promql(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PromQLQueryRequest>,
) -> Result<Json<MetricsQueryResponse>, ConsoleError> {
    let start = Instant::now();

    let vm_url = state
        .config
        .victoriametrics
        .url()
        .ok_or_else(|| ConsoleError::internal("VictoriaMetrics not configured"))?;

    let client = Client::new();
    let is_range_query = req.step.is_some();

    let (endpoint, params) = if let Some(step) = req.step.as_ref() {
        (
            format!("{}/api/v1/query_range", vm_url),
            vec![
                ("query", req.query.clone()),
                ("start", req.time_range.start.clone()),
                ("end", req.time_range.end.clone()),
                ("step", step.clone()),
            ],
        )
    } else {
        (
            format!("{}/api/v1/query", vm_url),
            vec![
                ("query", req.query.clone()),
                ("time", req.time_range.end.clone()),
            ],
        )
    };

    let response = client
        .get(&endpoint)
        .query(&params)
        .send()
        .await
        .map_err(|e| ConsoleError::internal(format!("VictoriaMetrics request failed: {}", e)))?;

    let vm_response: VmQueryResponse = response
        .json()
        .await
        .map_err(|e| ConsoleError::internal(format!("Invalid VictoriaMetrics response: {}", e)))?;

    if vm_response.status != "success" {
        return Err(ConsoleError::internal(
            vm_response
                .error
                .unwrap_or_else(|| "Unknown error".to_string()),
        ));
    }

    let data = vm_response
        .data
        .ok_or_else(|| ConsoleError::internal("No data in response"))?;

    let (result, series) = if is_range_query {
        let series: Vec<MetricSeries> = data
            .result
            .into_iter()
            .map(|r| MetricSeries {
                labels: r.metric,
                values: r
                    .values
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(ts, val)| {
                        let value = val.parse::<f64>().unwrap_or(0.0);
                        ((ts * 1000.0) as i64, value)
                    })
                    .collect(),
            })
            .collect();
        (None, Some(series))
    } else {
        let result: Vec<MetricResult> = data
            .result
            .into_iter()
            .map(|r| {
                let value = r
                    .value
                    .map(|(_, v)| v.parse::<f64>().unwrap_or(0.0))
                    .unwrap_or(0.0);
                MetricResult {
                    labels: r.metric,
                    value,
                }
            })
            .collect();
        (Some(result), None)
    };

    let duration_ms = start.elapsed().as_millis() as u64;

    Ok(Json(MetricsQueryResponse {
        meta: QueryMeta {
            metric: req.query.clone(),
            aggregation: "raw".to_string(),
            group_by: vec![],
            time_range: req.time_range,
            step: req.step,
            executed_at: chrono::Utc::now().to_rfc3339(),
            duration_ms,
        },
        result,
        series,
    }))
}
