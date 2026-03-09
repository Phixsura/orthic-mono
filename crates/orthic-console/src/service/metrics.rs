//! Metrics Service - Smart PromQL Generation for VictoriaMetrics
//!
//! This module provides intelligent PromQL query building based on metric types.
//! It follows Grafana best practices for query generation.
//!
//! Key features:
//! - Metric type registry (Counter, Gauge, Histogram, Summary)
//! - Smart rate interval calculation (like Grafana's $__rate_interval)
//! - Automatic histogram quantile handling with _bucket suffix
//! - Counter automatic rate/increase application

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use crate::error::ConsoleError;

/// Helper macro to register metrics with less boilerplate
macro_rules! register_metrics {
    ($registry:expr, $category:ident, [$(
        ($type:ident, $name:literal, $desc:literal, [$($label:literal),* $(,)?] $(, buckets: [$($bucket:expr),* $(,)?])?)
    ),* $(,)?]) => {
        $(
            $registry.register(MetricMetadata {
                name: $name.into(),
                metric_type: MetricType::$type,
                description: $desc.into(),
                labels: vec![$($label),*].into_iter().map(String::from).collect(),
                buckets: register_metrics!(@buckets $($($bucket),*)?),
                category: MetricCategory::$category,
            });
        )*
    };
    (@buckets) => { None };
    (@buckets $($bucket:expr),+) => { Some(vec![$($bucket),+]) };
}

// ==================== Metric Types ====================

/// Prometheus metric types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum MetricType {
    /// Counter: Only increases, resets on restart
    /// Query: rate() or increase()
    Counter,

    /// Gauge: Can increase or decrease, reflects current state
    /// Query: Direct aggregation (avg, max, min, sum)
    #[default]
    Gauge,

    /// Histogram: Data distribution, auto-generates _bucket/_count/_sum
    /// Query: `histogram_quantile(φ, rate(..._bucket[interval]))`
    Histogram,

    /// Summary: Client-side computed quantiles
    /// Query: Direct query with quantile label
    Summary,
}

// ==================== Metric Metadata ====================

/// Metadata for a registered metric
#[derive(Debug, Clone)]
pub struct MetricMetadata {
    pub name: String,
    pub metric_type: MetricType,
    pub description: String,
    pub labels: Vec<String>,
    pub buckets: Option<Vec<f64>>, // For Histogram
    pub category: MetricCategory,
}

impl MetricMetadata {
    /// Convert to MetricInfo for API response
    pub fn to_info(&self) -> MetricInfo {
        MetricInfo {
            name: self.name.clone(),
            display_name: Self::generate_display_name(&self.name),
            metric_type: self.metric_type,
            description: self.description.clone(),
            labels: self.labels.clone(),
            category: self.category,
            buckets: self.buckets.clone(),
        }
    }

    /// Generate human-readable display name from metric name
    fn generate_display_name(name: &str) -> String {
        // Remove prefix and suffix, convert to title case
        let name = name.strip_prefix("orthic_gateway_").unwrap_or(name);

        // Remove common suffixes
        let name = name
            .strip_suffix("_total")
            .or_else(|| name.strip_suffix("_gauge"))
            .or_else(|| name.strip_suffix("_histogram"))
            .or_else(|| name.strip_suffix("_seconds"))
            .unwrap_or(name);

        // Convert snake_case to Title Case
        name.split('_')
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    None => String::new(),
                    Some(first) => first.to_uppercase().chain(chars).collect(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

// ==================== Metric Registry ====================

/// Category for grouping metrics in UI
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum MetricCategory {
    Core,
    ApiKey,
    Security,
    Guardrails,
    Prompt,
    Transform,
    Cache,
    Quota,
    Routing,
    Provider,
    Logging,
    System,
}

impl MetricCategory {
    /// Get display name for UI
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Core => "Core Requests",
            Self::ApiKey => "API Keys",
            Self::Security => "Security",
            Self::Guardrails => "Guardrails",
            Self::Prompt => "Prompt Engineering",
            Self::Transform => "Transforms",
            Self::Cache => "Cache",
            Self::Quota => "Quota & Budget",
            Self::Routing => "Routing",
            Self::Provider => "Providers",
            Self::Logging => "Logging",
            Self::System => "System",
        }
    }
}

/// Metric info for frontend registry API
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MetricInfo {
    pub name: String,
    pub display_name: String,
    pub metric_type: MetricType,
    pub description: String,
    pub labels: Vec<String>,
    pub category: MetricCategory,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buckets: Option<Vec<f64>>,
}

/// Registry of known metrics with their types
pub struct MetricRegistry {
    metrics: HashMap<String, MetricMetadata>,
}

impl Default for MetricRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricRegistry {
    pub fn new() -> Self {
        Self {
            metrics: HashMap::new(),
        }
    }

    /// Create registry with all known orthic_gateway metrics (43 total).
    ///
    /// Synced with docs/design/metrics-dashboard-v2.md.
    /// Organized into 8 sections: Core, Token, Cost, API Key, Provider,
    /// Quota, Security, and System metrics. Each section uses the
    /// `register_metrics!` macro to declare counters, gauges, and histograms.
    pub fn from_catalog() -> Self {
        let mut registry = Self::new();

        // 1. 核心请求指标 (5个)
        register_metrics!(registry, Core, [
            (Counter, "orthic_gateway_requests_total", "Total requests processed",
                ["org_id", "workspace_id", "route_id", "provider", "model", "status", "error_type", "streaming"]),
            // NOTE: Uses `_seconds` suffix per Prometheus naming convention (not `_histogram`)
            // Must match orthic-telemetry/src/metrics.rs: REQUEST_DURATION_HISTOGRAM
            (Histogram, "orthic_gateway_request_duration_seconds", "End-to-end request latency (seconds)",
                ["org_id", "workspace_id", "route_id", "provider", "model", "streaming"],
                buckets: [0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0]),
            (Counter, "orthic_gateway_tokens_total", "Tokens processed",
                ["org_id", "workspace_id", "route_id", "provider", "model", "direction"]),
            (Counter, "orthic_gateway_cost_micro_cents_total", "Cost in micro-cents",
                ["org_id", "workspace_id", "route_id", "provider", "model"]),
            // NOTE: Uses `_seconds` suffix per Prometheus naming convention (not `_histogram`)
            // Must match orthic-telemetry/src/metrics.rs: TTFT_HISTOGRAM
            (Histogram, "orthic_gateway_time_to_first_token_seconds", "Time to first token (seconds)",
                ["org_id", "workspace_id", "route_id", "provider", "model"],
                buckets: [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0]),
        ]);

        // 2. API Key 指标 (3个)
        register_metrics!(
            registry,
            ApiKey,
            [
                (
                    Counter,
                    "orthic_gateway_api_key_requests_total",
                    "Requests per API key",
                    ["org_id", "workspace_id", "api_key_id", "status"]
                ),
                (
                    Counter,
                    "orthic_gateway_api_key_tokens_total",
                    "Tokens per API key",
                    ["org_id", "workspace_id", "api_key_id", "direction"]
                ),
                (
                    Counter,
                    "orthic_gateway_api_key_cost_micro_cents_total",
                    "Cost per API key",
                    ["org_id", "workspace_id", "api_key_id"]
                ),
            ]
        );

        // 3. Security 指标 (1个)
        register_metrics!(
            registry,
            Security,
            [(
                Counter,
                "orthic_gateway_security_checks_total",
                "Security check results",
                [
                    "org_id",
                    "workspace_id",
                    "route_id",
                    "check_type",
                    "result",
                    "failure_reason"
                ]
            ),]
        );

        // 4. Guardrails 指标 (2个)
        register_metrics!(registry, Guardrails, [
            (Counter, "orthic_gateway_guardrails_total", "Guardrail check results",
                ["org_id", "workspace_id", "route_id", "stage", "guard_type", "guard_name", "action", "result"]),
            // NOTE: Uses `_seconds` suffix per Prometheus naming convention
            // Must match orthic-telemetry/src/metrics.rs: GUARDRAILS_DURATION_HISTOGRAM
            (Histogram, "orthic_gateway_guardrails_duration_seconds", "Guardrail check latency (seconds)",
                ["org_id", "workspace_id", "route_id", "stage", "guard_type"],
                buckets: [0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5]),
        ]);

        // 5. Prompt Engineering 指标 (2个)
        register_metrics!(
            registry,
            Prompt,
            [
                (
                    Counter,
                    "orthic_gateway_prompt_operations_total",
                    "Prompt engineering operations",
                    ["org_id", "workspace_id", "route_id", "operation"]
                ),
                (
                    Counter,
                    "orthic_gateway_prompt_tokens_injected_total",
                    "Tokens added by prompt engineering",
                    ["org_id", "workspace_id", "route_id", "source"]
                ),
            ]
        );

        // 6. Transform 指标 (2个)
        register_metrics!(
            registry,
            Transform,
            [
                (
                    Counter,
                    "orthic_gateway_transform_operations_total",
                    "Transform operations",
                    ["org_id", "workspace_id", "route_id", "stage", "operation"]
                ),
                (
                    Counter,
                    "orthic_gateway_message_truncation_total",
                    "Message truncation events",
                    ["org_id", "workspace_id", "route_id", "reason", "strategy"]
                ),
            ]
        );

        // 7. Cache 指标 (4个)
        register_metrics!(registry, Cache, [
            (Counter, "orthic_gateway_cache_operations_total", "Cache operations",
                ["org_id", "workspace_id", "route_id", "cache_type", "operation"]),
            (Histogram, "orthic_gateway_cache_similarity_histogram", "Semantic cache similarity ratio (0-1)",
                ["org_id", "workspace_id", "route_id", "result"],
                buckets: [0.7, 0.75, 0.8, 0.85, 0.9, 0.92, 0.95, 0.98, 1.0]),
            (Counter, "orthic_gateway_cache_tokens_saved_total", "Tokens saved by cache",
                ["org_id", "workspace_id", "route_id", "cache_type", "direction"]),
            (Counter, "orthic_gateway_cache_cost_saved_micro_cents_total", "Cost saved by cache",
                ["org_id", "workspace_id", "route_id", "cache_type"]),
        ]);

        // 8. Quota 指标 (10个)
        register_metrics!(
            registry,
            Quota,
            [
                (
                    Gauge,
                    "orthic_gateway_quota_remaining_gauge",
                    "Remaining quota (workspace level)",
                    ["org_id", "workspace_id", "quota_type"]
                ),
                (
                    Gauge,
                    "orthic_gateway_quota_limit_gauge",
                    "Quota limit",
                    ["org_id", "workspace_id", "quota_type"]
                ),
                (
                    Counter,
                    "orthic_gateway_quota_exceeded_total",
                    "Quota exceeded events",
                    ["org_id", "workspace_id", "quota_type"]
                ),
                (
                    Gauge,
                    "orthic_gateway_budget_used_gauge",
                    "Current budget usage (micro_cents)",
                    ["org_id", "workspace_id", "budget_type"]
                ),
                (
                    Gauge,
                    "orthic_gateway_budget_limit_gauge",
                    "Budget limit (micro_cents)",
                    ["org_id", "workspace_id", "budget_type"]
                ),
                (
                    Counter,
                    "orthic_gateway_budget_alert_triggered_total",
                    "Budget alert triggers",
                    ["org_id", "workspace_id", "budget_type", "threshold"]
                ),
                (
                    Gauge,
                    "orthic_gateway_api_key_quota_remaining_gauge",
                    "Remaining quota (API key level)",
                    ["org_id", "workspace_id", "api_key_id", "quota_type"]
                ),
                (
                    Gauge,
                    "orthic_gateway_concurrency_current_gauge",
                    "Current concurrent requests",
                    ["org_id", "workspace_id", "route_id"]
                ),
                (
                    Gauge,
                    "orthic_gateway_concurrency_queue_size_gauge",
                    "Current queue size",
                    ["org_id", "workspace_id", "route_id"]
                ),
                (
                    Counter,
                    "orthic_gateway_concurrency_queue_timeout_total",
                    "Queue timeout events",
                    ["org_id", "workspace_id", "route_id"]
                ),
            ]
        );

        // 9. Routing 指标 (6个)
        register_metrics!(
            registry,
            Routing,
            [
                (
                    Counter,
                    "orthic_gateway_route_matches_total",
                    "Route match count",
                    ["org_id", "workspace_id", "route_id"]
                ),
                (
                    Counter,
                    "orthic_gateway_routing_decisions_total",
                    "Routing strategy decisions",
                    [
                        "org_id",
                        "workspace_id",
                        "route_id",
                        "strategy",
                        "selected_provider",
                        "selected_model",
                        "selection_reason"
                    ]
                ),
                (
                    Counter,
                    "orthic_gateway_semantic_routing_matches_total",
                    "Semantic routing intent matches",
                    [
                        "org_id",
                        "workspace_id",
                        "route_id",
                        "intent",
                        "target_provider",
                        "target_model"
                    ]
                ),
                (
                    Gauge,
                    "orthic_gateway_smart_routing_score_gauge",
                    "Smart routing candidate score",
                    [
                        "org_id",
                        "workspace_id",
                        "route_id",
                        "candidate_provider",
                        "candidate_model",
                        "score_type"
                    ]
                ),
                (
                    Counter,
                    "orthic_gateway_fallbacks_total",
                    "Fallback events",
                    [
                        "org_id",
                        "workspace_id",
                        "route_id",
                        "from_provider",
                        "to_provider",
                        "reason"
                    ]
                ),
                (
                    Counter,
                    "orthic_gateway_retries_total",
                    "Retry attempts",
                    [
                        "org_id",
                        "workspace_id",
                        "route_id",
                        "provider",
                        "attempt",
                        "reason"
                    ]
                ),
            ]
        );

        // 10. Provider 指标 (4个)
        register_metrics!(registry, Provider, [
            (Counter, "orthic_gateway_provider_requests_total", "Provider upstream requests",
                ["provider", "model", "status", "status_code"]),
            // NOTE: Uses `_seconds` suffix per Prometheus naming convention
            // Must match orthic-telemetry/src/metrics.rs: PROVIDER_DURATION_HISTOGRAM
            (Histogram, "orthic_gateway_provider_duration_seconds", "Provider latency (seconds)",
                ["provider", "model"],
                buckets: [0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0]),
            (Gauge, "orthic_gateway_provider_up_gauge", "Provider health status (1=up, 0=down)",
                ["provider"]),
            (Gauge, "orthic_gateway_provider_rate_limit_remaining_gauge", "Provider rate limit remaining",
                ["provider", "limit_type"]),
        ]);

        // 11. Logging 指标 (2个)
        register_metrics!(
            registry,
            Logging,
            [
                (
                    Counter,
                    "orthic_gateway_logging_sampled_total",
                    "Logging sampling decisions",
                    ["org_id", "workspace_id", "route_id", "decision", "rule"]
                ),
                (
                    Counter,
                    "orthic_gateway_logging_redacted_total",
                    "Redaction events",
                    ["org_id", "workspace_id", "route_id", "field_type"]
                ),
            ]
        );

        // 12. 系统指标 (2个)
        register_metrics!(
            registry,
            System,
            [
                (
                    Gauge,
                    "orthic_gateway_active_requests_gauge",
                    "In-flight requests",
                    ["org_id", "workspace_id", "provider"]
                ),
                (
                    Gauge,
                    "orthic_gateway_active_connections_gauge",
                    "Active connections to providers",
                    ["provider"]
                ),
            ]
        );

        registry
    }

    /// Register a metric
    pub fn register(&mut self, metadata: MetricMetadata) {
        self.metrics.insert(metadata.name.clone(), metadata);
    }

    /// Get metric type (registry first, then infer from name)
    pub fn get_type(&self, metric_name: &str) -> MetricType {
        // 1. Check registry
        if let Some(meta) = self.metrics.get(metric_name) {
            return meta.metric_type;
        }

        // 2. Infer from naming convention
        Self::infer_type_from_name(metric_name)
    }

    /// Get metric metadata
    pub fn get_metadata(&self, metric_name: &str) -> Option<&MetricMetadata> {
        self.metrics.get(metric_name)
    }

    /// Get all metrics as MetricInfo list for API
    pub fn to_info_list(&self) -> Vec<MetricInfo> {
        let mut list: Vec<MetricInfo> = self.metrics.values().map(|m| m.to_info()).collect();
        // Sort by category, then by name for consistent ordering
        list.sort_by(|a, b| match (a.category as u8).cmp(&(b.category as u8)) {
            std::cmp::Ordering::Equal => a.name.cmp(&b.name),
            other => other,
        });
        list
    }

    /// Get metrics count
    pub fn len(&self) -> usize {
        self.metrics.len()
    }

    /// Check if registry is empty
    pub fn is_empty(&self) -> bool {
        self.metrics.is_empty()
    }

    /// Infer metric type from naming convention (Prometheus standard + orthic convention)
    ///
    /// Naming convention:
    /// - Counter: `_total` suffix (OpenMetrics standard)
    /// - Histogram: `_histogram` suffix (orthic convention) or `_bucket/_count/_sum` (Prometheus auto-generated)
    /// - Gauge: `_gauge` suffix (orthic convention) or fallback for unknown
    fn infer_type_from_name(name: &str) -> MetricType {
        if name.ends_with("_total") {
            MetricType::Counter
        } else if name.ends_with("_histogram") {
            MetricType::Histogram
        } else if name.ends_with("_seconds") && name.contains("duration") {
            // Prometheus naming convention: duration metrics with _seconds suffix are histograms
            // e.g., orthic_gateway_request_duration_seconds, orthic_gateway_provider_duration_seconds
            MetricType::Histogram
        } else if name.ends_with("_seconds") && name.contains("time_to_first_token") {
            // TTFT histogram: orthic_gateway_time_to_first_token_seconds
            MetricType::Histogram
        } else if name.ends_with("_gauge") {
            MetricType::Gauge
        } else if name.ends_with("_bucket") || name.ends_with("_count") || name.ends_with("_sum") {
            // Prometheus auto-generated histogram sub-metrics
            MetricType::Histogram
        } else if name.ends_with("_info") || name.contains("_created") {
            MetricType::Gauge
        } else {
            // Default to Gauge for unknown metrics
            MetricType::Gauge
        }
    }
}

// ==================== Filter Value ====================

/// Filter value - single string or multiple strings
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum FilterValue {
    Single(String),
    Multiple(Vec<String>),
}

// ==================== Query Request ====================

/// Metrics query request
#[derive(Debug, Clone, Deserialize)]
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

/// Time range for queries
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TimeRange {
    pub start: String,
    pub end: String,
}

// ==================== PromQL Builder ====================

/// Smart PromQL query builder
pub struct PromQLBuilder {
    registry: Arc<MetricRegistry>,
    scrape_interval: Duration,
}

impl PromQLBuilder {
    /// Create a new builder with default scrape interval (15s)
    pub fn new(registry: Arc<MetricRegistry>) -> Self {
        Self {
            registry,
            scrape_interval: Duration::from_secs(15),
        }
    }

    /// Create with custom scrape interval
    pub fn with_scrape_interval(registry: Arc<MetricRegistry>, scrape_interval: Duration) -> Self {
        Self {
            registry,
            scrape_interval,
        }
    }

    /// Build PromQL query based on metric type and aggregation
    pub fn build(&self, req: &MetricsQueryRequest) -> Result<String, ConsoleError> {
        let metric_type = self.registry.get_type(&req.metric);
        let rate_interval = self.calculate_rate_interval(req.step.as_deref());

        let query = match (metric_type, req.aggregation.as_str()) {
            // ==================== Counter ====================
            (MetricType::Counter, "rate") => self.build_counter_rate(req, &rate_interval)?,

            (MetricType::Counter, "increase") => {
                self.build_counter_increase(req, &rate_interval)?
            }

            (MetricType::Counter, agg @ ("sum" | "avg" | "max" | "min")) => {
                // Counter aggregation needs increase() first
                self.build_counter_aggregation(req, &rate_interval, agg)?
            }

            // ==================== Gauge ====================
            (MetricType::Gauge, agg @ ("sum" | "avg" | "max" | "min" | "count")) => {
                self.build_gauge_aggregation(req, agg)?
            }

            (MetricType::Gauge, "rate") => {
                // Gauge can also calculate rate of change
                self.build_gauge_rate(req, &rate_interval)?
            }

            // ==================== Histogram ====================
            (MetricType::Histogram, agg @ ("p50" | "p90" | "p95" | "p99")) => {
                self.build_histogram_quantile(req, agg, &rate_interval)?
            }

            (MetricType::Histogram, "avg") => self.build_histogram_avg(req, &rate_interval)?,

            (MetricType::Histogram, "sum") => {
                // Sum of histogram values (total time/size)
                self.build_histogram_sum(req, &rate_interval)?
            }

            // ==================== Summary ====================
            (MetricType::Summary, agg @ ("p50" | "p90" | "p95" | "p99")) => {
                self.build_summary_quantile(req, agg)?
            }

            // ==================== Common ====================
            (_, "count_distinct") => self.build_count_distinct(req)?,

            // Fallback - treat as gauge
            (_, agg) => {
                tracing::warn!(
                    metric = %req.metric,
                    metric_type = ?metric_type,
                    aggregation = %agg,
                    "Unknown aggregation, treating as gauge"
                );
                self.build_gauge_aggregation(req, agg)?
            }
        };

        // Apply limit with topk/bottomk
        let query = self.apply_limit(query, req.limit, req.order_by.as_deref());

        Ok(query)
    }

    /// Calculate rate interval (like Grafana's $__rate_interval)
    /// Ensures at least 4 scrape intervals to avoid gaps
    ///
    /// For range queries (step provided): rate_interval = max(4 * scrape_interval, step)
    /// For instant queries (no step): rate_interval = 5m (reasonable default for dashboard stats)
    fn calculate_rate_interval(&self, step: Option<&str>) -> String {
        let scrape_secs = self.scrape_interval.as_secs();

        let interval_secs = match step {
            Some(s) => {
                let step_secs = Self::parse_duration(s);
                // rate_interval = max(4 * scrape_interval, step)
                std::cmp::max(4 * scrape_secs, step_secs)
            }
            None => {
                // For instant queries, use 5 minutes as default lookback window
                // This provides a good balance between accuracy and responsiveness
                std::cmp::max(4 * scrape_secs, 300)
            }
        };

        format!("{}s", interval_secs)
    }

    // ==================== Counter Queries ====================

    fn build_counter_rate(
        &self,
        req: &MetricsQueryRequest,
        rate_interval: &str,
    ) -> Result<String, ConsoleError> {
        let selector = self.build_selector(&req.metric, &req.filters);
        let rate_expr = format!("rate({}[{}])", selector, rate_interval);

        Ok(self.apply_aggregation(&rate_expr, req.group_by.as_ref(), "sum"))
    }

    fn build_counter_increase(
        &self,
        req: &MetricsQueryRequest,
        rate_interval: &str,
    ) -> Result<String, ConsoleError> {
        let selector = self.build_selector(&req.metric, &req.filters);
        let increase_expr = format!("increase({}[{}])", selector, rate_interval);

        Ok(self.apply_aggregation(&increase_expr, req.group_by.as_ref(), "sum"))
    }

    fn build_counter_aggregation(
        &self,
        req: &MetricsQueryRequest,
        rate_interval: &str,
        agg: &str,
    ) -> Result<String, ConsoleError> {
        let selector = self.build_selector(&req.metric, &req.filters);
        let increase_expr = format!("increase({}[{}])", selector, rate_interval);

        Ok(self.apply_aggregation(&increase_expr, req.group_by.as_ref(), agg))
    }

    // ==================== Gauge Queries ====================

    fn build_gauge_aggregation(
        &self,
        req: &MetricsQueryRequest,
        agg: &str,
    ) -> Result<String, ConsoleError> {
        let selector = self.build_selector(&req.metric, &req.filters);

        Ok(self.apply_aggregation(&selector, req.group_by.as_ref(), agg))
    }

    fn build_gauge_rate(
        &self,
        req: &MetricsQueryRequest,
        rate_interval: &str,
    ) -> Result<String, ConsoleError> {
        let selector = self.build_selector(&req.metric, &req.filters);
        let rate_expr = format!("rate({}[{}])", selector, rate_interval);

        Ok(self.apply_aggregation(&rate_expr, req.group_by.as_ref(), "sum"))
    }

    // ==================== Histogram Queries ====================

    fn build_histogram_quantile(
        &self,
        req: &MetricsQueryRequest,
        agg: &str,
        rate_interval: &str,
    ) -> Result<String, ConsoleError> {
        let quantile = match agg {
            "p50" => 0.50,
            "p90" => 0.90,
            "p95" => 0.95,
            "p99" => 0.99,
            _ => {
                return Err(ConsoleError::validation_error(format!(
                    "Invalid quantile: {}",
                    agg
                )))
            }
        };

        // Build _bucket selector
        let bucket_metric = format!("{}_bucket", req.metric);
        let bucket_selector = self.build_selector(&bucket_metric, &req.filters);

        // rate(_bucket[interval])
        let rate_expr = format!("rate({}[{}])", bucket_selector, rate_interval);

        // sum by (le, ...group_by) (rate(...))
        let mut group_labels = vec!["le".to_string()];
        if let Some(ref group_by) = req.group_by {
            group_labels.extend(group_by.clone());
        }
        let sum_expr = format!("sum by ({}) ({})", group_labels.join(","), rate_expr);

        // histogram_quantile(φ, ...)
        Ok(format!("histogram_quantile({}, {})", quantile, sum_expr))
    }

    fn build_histogram_avg(
        &self,
        req: &MetricsQueryRequest,
        rate_interval: &str,
    ) -> Result<String, ConsoleError> {
        let sum_metric = format!("{}_sum", req.metric);
        let count_metric = format!("{}_count", req.metric);

        let sum_selector = self.build_selector(&sum_metric, &req.filters);
        let count_selector = self.build_selector(&count_metric, &req.filters);

        let sum_rate = format!("rate({}[{}])", sum_selector, rate_interval);
        let count_rate = format!("rate({}[{}])", count_selector, rate_interval);

        let sum_agg = self.apply_aggregation(&sum_rate, req.group_by.as_ref(), "sum");
        let count_agg = self.apply_aggregation(&count_rate, req.group_by.as_ref(), "sum");

        Ok(format!("({}) / ({})", sum_agg, count_agg))
    }

    fn build_histogram_sum(
        &self,
        req: &MetricsQueryRequest,
        rate_interval: &str,
    ) -> Result<String, ConsoleError> {
        let sum_metric = format!("{}_sum", req.metric);
        let sum_selector = self.build_selector(&sum_metric, &req.filters);
        let rate_expr = format!("rate({}[{}])", sum_selector, rate_interval);

        Ok(self.apply_aggregation(&rate_expr, req.group_by.as_ref(), "sum"))
    }

    // ==================== Summary Queries ====================

    fn build_summary_quantile(
        &self,
        req: &MetricsQueryRequest,
        agg: &str,
    ) -> Result<String, ConsoleError> {
        let quantile = match agg {
            "p50" => "0.5",
            "p90" => "0.9",
            "p95" => "0.95",
            "p99" => "0.99",
            _ => {
                return Err(ConsoleError::validation_error(format!(
                    "Invalid quantile: {}",
                    agg
                )))
            }
        };

        // Add quantile filter
        let mut filters = req.filters.clone().unwrap_or_default();
        filters.insert(
            "quantile".to_string(),
            FilterValue::Single(quantile.to_string()),
        );

        let selector = self.build_selector(&req.metric, &Some(filters));

        Ok(self.apply_aggregation(&selector, req.group_by.as_ref(), "avg"))
    }

    // ==================== Count Distinct ====================

    fn build_count_distinct(&self, req: &MetricsQueryRequest) -> Result<String, ConsoleError> {
        let distinct_by = req.distinct_by.as_ref().ok_or_else(|| {
            ConsoleError::validation_error("distinct_by required for count_distinct")
        })?;

        let selector = self.build_selector(&req.metric, &req.filters);

        Ok(format!("count(count by ({}) ({}))", distinct_by, selector))
    }

    // ==================== Helpers ====================

    fn build_selector(
        &self,
        metric: &str,
        filters: &Option<HashMap<String, FilterValue>>,
    ) -> String {
        let mut selector = metric.to_string();

        if let Some(ref filters) = filters {
            let matchers: Vec<String> = filters
                .iter()
                .filter_map(|(k, v)| {
                    match v {
                        FilterValue::Single(val) => {
                            // Skip if value is "*" or empty (means "all values")
                            if val.is_empty() || val == "*" {
                                None
                            } else {
                                Some(format!("{}=\"{}\"", k, val))
                            }
                        }
                        FilterValue::Multiple(vals) => {
                            // Filter out "*" and empty values
                            let filtered: Vec<&String> =
                                vals.iter().filter(|v| !v.is_empty() && *v != "*").collect();
                            if filtered.is_empty() {
                                None
                            } else {
                                Some(format!(
                                    "{}=~\"{}\"",
                                    k,
                                    filtered
                                        .iter()
                                        .map(|s| s.as_str())
                                        .collect::<Vec<_>>()
                                        .join("|")
                                ))
                            }
                        }
                    }
                })
                .collect();

            if !matchers.is_empty() {
                selector = format!("{}{{{}}}", selector, matchers.join(","));
            }
        }

        selector
    }

    fn apply_aggregation(&self, expr: &str, group_by: Option<&Vec<String>>, agg: &str) -> String {
        match group_by {
            Some(labels) if !labels.is_empty() => {
                format!("{} by ({}) ({})", agg, labels.join(","), expr)
            }
            _ => format!("{}({})", agg, expr),
        }
    }

    fn apply_limit(&self, query: String, limit: Option<usize>, order_by: Option<&str>) -> String {
        match (limit, order_by) {
            (Some(limit), Some("value_desc")) => format!("topk({}, {})", limit, query),
            (Some(limit), Some("value_asc")) => format!("bottomk({}, {})", limit, query),
            _ => query,
        }
    }

    /// Parse duration string to seconds
    fn parse_duration(s: &str) -> u64 {
        let len = s.len();
        if len < 2 {
            return 300;
        }

        let (num_str, unit) = s.split_at(len - 1);
        let num: u64 = num_str.parse().unwrap_or(5);

        match unit {
            "s" => num,
            "m" => num * 60,
            "h" => num * 3600,
            "d" => num * 86400,
            "w" => num * 604800,
            _ => 300,
        }
    }
}

// ==================== Tests ====================

#[cfg(test)]
mod tests {
    use super::*;

    fn create_builder() -> PromQLBuilder {
        let registry = Arc::new(MetricRegistry::from_catalog());
        PromQLBuilder::new(registry)
    }

    #[test]
    fn test_counter_rate() {
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "rate".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("rate(orthic_gateway_requests_total"));
        assert!(query.contains("[60s]"));
    }

    #[test]
    fn test_counter_rate_with_group_by() {
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "rate".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("sum by (provider)"));
        assert!(query.contains("rate(orthic_gateway_requests_total"));
    }

    #[test]
    fn test_histogram_p99() {
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "p99".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("histogram_quantile(0.99"));
        assert!(query.contains("_bucket"));
        assert!(query.contains("rate("));
        assert!(query.contains("sum by (le)"));
    }

    #[test]
    fn test_histogram_p99_with_group_by() {
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "p99".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("histogram_quantile(0.99"));
        assert!(query.contains("sum by (le,provider)"));
    }

    #[test]
    fn test_histogram_avg() {
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("_sum"));
        assert!(query.contains("_count"));
        assert!(query.contains(") / ("));
    }

    #[test]
    fn test_gauge_aggregation() {
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_active_connections_gauge".into(),
            aggregation: "sum".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: None,
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("sum by (provider)"));
        assert!(query.contains("orthic_gateway_active_connections_gauge"));
        // Should NOT contain rate for gauge
        assert!(!query.contains("rate("));
    }

    #[test]
    fn test_rate_interval_calculation() {
        let registry = Arc::new(MetricRegistry::from_catalog());
        let builder = PromQLBuilder::with_scrape_interval(registry, Duration::from_secs(15));

        // Step 1m (60s) -> max(4*15=60, 60) = 60s
        assert_eq!(builder.calculate_rate_interval(Some("1m")), "60s");

        // Step 30s -> max(4*15=60, 30) = 60s (rate_interval >= 4 * scrape)
        assert_eq!(builder.calculate_rate_interval(Some("30s")), "60s");

        // Step 5m (300s) -> max(60, 300) = 300s
        assert_eq!(builder.calculate_rate_interval(Some("5m")), "300s");

        // No step (instant query) -> max(60, 300) = 300s (5m default)
        assert_eq!(builder.calculate_rate_interval(None), "300s");
    }

    #[test]
    fn test_filters() {
        let builder = create_builder();
        let mut filters = HashMap::new();
        filters.insert("provider".to_string(), FilterValue::Single("openai".into()));
        filters.insert(
            "status".to_string(),
            FilterValue::Multiple(vec!["success".into(), "error".into()]),
        );

        let req = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "rate".into(),
            distinct_by: None,
            group_by: None,
            filters: Some(filters),
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("provider=\"openai\""));
        assert!(query.contains("status=~\"success|error\""));
    }

    #[test]
    fn test_infer_type_from_name() {
        // Counter: _total suffix
        assert_eq!(
            MetricRegistry::infer_type_from_name("http_requests_total"),
            MetricType::Counter
        );
        assert_eq!(
            MetricRegistry::infer_type_from_name("process_cpu_seconds_total"),
            MetricType::Counter
        );

        // Histogram: _histogram suffix (orthic convention)
        assert_eq!(
            MetricRegistry::infer_type_from_name("orthic_gateway_request_duration_seconds"),
            MetricType::Histogram
        );
        assert_eq!(
            MetricRegistry::infer_type_from_name("orthic_gateway_cache_similarity_histogram"),
            MetricType::Histogram
        );

        // Histogram: Prometheus auto-generated suffixes
        assert_eq!(
            MetricRegistry::infer_type_from_name("http_request_duration_bucket"),
            MetricType::Histogram
        );
        assert_eq!(
            MetricRegistry::infer_type_from_name("http_request_duration_count"),
            MetricType::Histogram
        );
        assert_eq!(
            MetricRegistry::infer_type_from_name("http_request_duration_sum"),
            MetricType::Histogram
        );

        // Gauge: _gauge suffix (orthic convention)
        assert_eq!(
            MetricRegistry::infer_type_from_name("orthic_gateway_active_connections_gauge"),
            MetricType::Gauge
        );
        assert_eq!(
            MetricRegistry::infer_type_from_name("orthic_gateway_quota_remaining_gauge"),
            MetricType::Gauge
        );

        // Gauge: fallback for unknown
        assert_eq!(
            MetricRegistry::infer_type_from_name("go_goroutines"),
            MetricType::Gauge
        );
    }

    // ==================== 设计文档 3.5.6 查询示例对照测试 ====================

    #[test]
    fn test_counter_increase() {
        // 设计文档场景3: Counter increase
        // 预期: sum(increase(requests_total[interval]))
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "increase".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("increase(orthic_gateway_requests_total"));
        assert!(query.contains("[60s]"));
        assert!(query.contains("sum("));
    }

    #[test]
    fn test_gauge_avg_no_group_by() {
        // 设计文档场景4: Gauge avg (无 group_by)
        // 预期: avg(active_connections_gauge)
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_active_connections_gauge".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: None,
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert_eq!(query, "avg(orthic_gateway_active_connections_gauge)");
        // Gauge 不应该有 rate
        assert!(!query.contains("rate("));
    }

    #[test]
    fn test_histogram_p50() {
        // 设计文档场景6变体: Histogram p50
        let builder = create_builder();
        let req = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "p50".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };

        let query = builder.build(&req).unwrap();
        assert!(query.contains("histogram_quantile(0.5"));
        assert!(query.contains("_bucket"));
        assert!(query.contains("rate("));
        assert!(query.contains("sum by (le)"));
    }

    #[test]
    fn test_all_8_scenarios_from_design_doc() {
        let builder = create_builder();

        // 场景1: Counter rate
        let req1 = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "rate".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q1 = builder.build(&req1).unwrap();
        assert!(
            q1.contains("rate(orthic_gateway_requests_total[60s])"),
            "场景1失败: {}",
            q1
        );

        // 场景2: Counter by provider
        let req2 = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "rate".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q2 = builder.build(&req2).unwrap();
        assert!(q2.contains("sum by (provider)"), "场景2失败: {}", q2);

        // 场景3: Counter increase
        let req3 = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "increase".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q3 = builder.build(&req3).unwrap();
        assert!(
            q3.contains("increase(orthic_gateway_requests_total[60s])"),
            "场景3失败: {}",
            q3
        );

        // 场景4: Gauge avg (使用新命名 _gauge 后缀)
        let req4 = MetricsQueryRequest {
            metric: "orthic_gateway_active_connections_gauge".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: None,
            limit: None,
            order_by: None,
        };
        let q4 = builder.build(&req4).unwrap();
        assert_eq!(
            q4, "avg(orthic_gateway_active_connections_gauge)",
            "场景4失败: {}",
            q4
        );

        // 场景5: Gauge by provider
        let req5 = MetricsQueryRequest {
            metric: "orthic_gateway_active_connections_gauge".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: None,
            limit: None,
            order_by: None,
        };
        let q5 = builder.build(&req5).unwrap();
        assert_eq!(
            q5, "avg by (provider) (orthic_gateway_active_connections_gauge)",
            "场景5失败: {}",
            q5
        );

        // 场景6: Histogram p99 (使用新命名 _histogram 后缀)
        let req6 = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "p99".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q6 = builder.build(&req6).unwrap();
        assert!(q6.contains("histogram_quantile(0.99"), "场景6失败: {}", q6);
        assert!(q6.contains("_bucket[60s]"), "场景6失败: {}", q6);
        assert!(q6.contains("sum by (le)"), "场景6失败: {}", q6);

        // 场景7: Histogram p99 by provider
        let req7 = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "p99".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q7 = builder.build(&req7).unwrap();
        assert!(q7.contains("histogram_quantile(0.99"), "场景7失败: {}", q7);
        assert!(q7.contains("sum by (le,provider)"), "场景7失败: {}", q7);

        // 场景8: Histogram avg
        let req8 = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_seconds".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange {
                start: "now-1h".into(),
                end: "now".into(),
            },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q8 = builder.build(&req8).unwrap();
        assert!(q8.contains("_sum[60s]"), "场景8失败 - 缺少 _sum: {}", q8);
        assert!(
            q8.contains("_count[60s]"),
            "场景8失败 - 缺少 _count: {}",
            q8
        );
        assert!(q8.contains(") / ("), "场景8失败 - 缺少除法: {}", q8);
    }
}
