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

// ==================== Metric Types ====================

/// Prometheus metric types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricType {
    /// Counter: Only increases, resets on restart
    /// Query: rate() or increase()
    Counter,

    /// Gauge: Can increase or decrease, reflects current state
    /// Query: Direct aggregation (avg, max, min, sum)
    Gauge,

    /// Histogram: Data distribution, auto-generates _bucket/_count/_sum
    /// Query: histogram_quantile(φ, rate(..._bucket[interval]))
    Histogram,

    /// Summary: Client-side computed quantiles
    /// Query: Direct query with quantile label
    Summary,
}

impl Default for MetricType {
    fn default() -> Self {
        Self::Gauge
    }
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
}

// ==================== Metric Registry ====================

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

    /// Create registry with all known orthic_gateway metrics (43 total)
    /// Synced with docs/design/metrics-dashboard-v2.md
    pub fn from_catalog() -> Self {
        let mut registry = Self::new();

        // ============================================================================
        // 1. 核心请求指标 (5个: 3 Counter + 2 Histogram)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_requests_total".into(),
            metric_type: MetricType::Counter,
            description: "Total requests processed".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "provider", "model",
                "status", "error_type", "streaming",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_request_duration_histogram".into(),
            metric_type: MetricType::Histogram,
            description: "End-to-end request latency (seconds)".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "provider", "model", "streaming",
            ].into_iter().map(String::from).collect(),
            buckets: Some(vec![0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0]),
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_tokens_total".into(),
            metric_type: MetricType::Counter,
            description: "Tokens processed".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "provider", "model", "direction",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_cost_micro_cents_total".into(),
            metric_type: MetricType::Counter,
            description: "Cost in micro-cents".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "provider", "model",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_time_to_first_token_histogram".into(),
            metric_type: MetricType::Histogram,
            description: "Time to first token (seconds)".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "provider", "model",
            ].into_iter().map(String::from).collect(),
            buckets: Some(vec![0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0]),
        });

        // ============================================================================
        // 2. API Key 指标 (3个 Counter)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_api_key_requests_total".into(),
            metric_type: MetricType::Counter,
            description: "Requests per API key".into(),
            labels: vec!["org_id", "workspace_id", "api_key_id", "status"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_api_key_tokens_total".into(),
            metric_type: MetricType::Counter,
            description: "Tokens per API key".into(),
            labels: vec!["org_id", "workspace_id", "api_key_id", "direction"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_api_key_cost_micro_cents_total".into(),
            metric_type: MetricType::Counter,
            description: "Cost per API key".into(),
            labels: vec!["org_id", "workspace_id", "api_key_id"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 3. Security 指标 (1个 Counter)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_security_checks_total".into(),
            metric_type: MetricType::Counter,
            description: "Security check results".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "check_type", "result", "failure_reason",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 4. Guardrails 指标 (1 Counter + 1 Histogram)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_guardrails_total".into(),
            metric_type: MetricType::Counter,
            description: "Guardrail check results".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "stage", "guard_type",
                "guard_name", "action", "result",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_guardrails_duration_histogram".into(),
            metric_type: MetricType::Histogram,
            description: "Guardrail check latency (seconds)".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "stage", "guard_type"]
                .into_iter().map(String::from).collect(),
            buckets: Some(vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5]),
        });

        // ============================================================================
        // 5. Prompt Engineering 指标 (2个 Counter)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_prompt_operations_total".into(),
            metric_type: MetricType::Counter,
            description: "Prompt engineering operations".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "operation"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_prompt_tokens_injected_total".into(),
            metric_type: MetricType::Counter,
            description: "Tokens added by prompt engineering".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "source"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 6. Transform 指标 (2个 Counter)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_transform_operations_total".into(),
            metric_type: MetricType::Counter,
            description: "Transform operations".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "stage", "operation"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_message_truncation_total".into(),
            metric_type: MetricType::Counter,
            description: "Message truncation events".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "reason", "strategy"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 7. Cache 指标 (3 Counter + 1 Histogram)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_cache_operations_total".into(),
            metric_type: MetricType::Counter,
            description: "Cache operations".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "cache_type", "operation"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_cache_similarity_histogram".into(),
            metric_type: MetricType::Histogram,
            description: "Semantic cache similarity ratio (0-1)".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "result"]
                .into_iter().map(String::from).collect(),
            buckets: Some(vec![0.7, 0.75, 0.8, 0.85, 0.9, 0.92, 0.95, 0.98, 1.0]),
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_cache_tokens_saved_total".into(),
            metric_type: MetricType::Counter,
            description: "Tokens saved by cache".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "cache_type", "direction"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_cache_cost_saved_micro_cents_total".into(),
            metric_type: MetricType::Counter,
            description: "Cost saved by cache".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "cache_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 8. Quota 指标 (4 Counter + 6 Gauge)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_quota_remaining_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Remaining quota (workspace level)".into(),
            labels: vec!["org_id", "workspace_id", "quota_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_quota_limit_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Quota limit".into(),
            labels: vec!["org_id", "workspace_id", "quota_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_quota_exceeded_total".into(),
            metric_type: MetricType::Counter,
            description: "Quota exceeded events".into(),
            labels: vec!["org_id", "workspace_id", "quota_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_budget_used_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Current budget usage (micro_cents)".into(),
            labels: vec!["org_id", "workspace_id", "budget_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_budget_limit_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Budget limit (micro_cents)".into(),
            labels: vec!["org_id", "workspace_id", "budget_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_budget_alert_triggered_total".into(),
            metric_type: MetricType::Counter,
            description: "Budget alert triggers".into(),
            labels: vec!["org_id", "workspace_id", "budget_type", "threshold"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_api_key_quota_remaining_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Remaining quota (API key level)".into(),
            labels: vec!["org_id", "workspace_id", "api_key_id", "quota_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_concurrency_current_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Current concurrent requests".into(),
            labels: vec!["org_id", "workspace_id", "route_id"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_concurrency_queue_size_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Current queue size".into(),
            labels: vec!["org_id", "workspace_id", "route_id"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_concurrency_queue_timeout_total".into(),
            metric_type: MetricType::Counter,
            description: "Queue timeout events".into(),
            labels: vec!["org_id", "workspace_id", "route_id"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 9. Routing 指标 (5 Counter + 1 Gauge)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_route_matches_total".into(),
            metric_type: MetricType::Counter,
            description: "Route match count".into(),
            labels: vec!["org_id", "workspace_id", "route_id"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_routing_decisions_total".into(),
            metric_type: MetricType::Counter,
            description: "Routing strategy decisions".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "strategy",
                "selected_provider", "selected_model", "selection_reason",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_semantic_routing_matches_total".into(),
            metric_type: MetricType::Counter,
            description: "Semantic routing intent matches".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "intent",
                "target_provider", "target_model",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_smart_routing_score_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Smart routing candidate score".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id",
                "candidate_provider", "candidate_model", "score_type",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_fallbacks_total".into(),
            metric_type: MetricType::Counter,
            description: "Fallback events".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id",
                "from_provider", "to_provider", "reason",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_retries_total".into(),
            metric_type: MetricType::Counter,
            description: "Retry attempts".into(),
            labels: vec![
                "org_id", "workspace_id", "route_id", "provider", "attempt", "reason",
            ].into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 10. Provider 指标 (1 Counter + 1 Histogram + 2 Gauge)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_provider_requests_total".into(),
            metric_type: MetricType::Counter,
            description: "Provider upstream requests".into(),
            labels: vec!["provider", "model", "status", "status_code"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_provider_duration_histogram".into(),
            metric_type: MetricType::Histogram,
            description: "Provider latency (seconds)".into(),
            labels: vec!["provider", "model"]
                .into_iter().map(String::from).collect(),
            buckets: Some(vec![0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0]),
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_provider_up_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Provider health status (1=up, 0=down)".into(),
            labels: vec!["provider"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_provider_rate_limit_remaining_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Provider rate limit remaining".into(),
            labels: vec!["provider", "limit_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 11. Logging 指标 (2个 Counter)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_logging_sampled_total".into(),
            metric_type: MetricType::Counter,
            description: "Logging sampling decisions".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "decision", "rule"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_logging_redacted_total".into(),
            metric_type: MetricType::Counter,
            description: "Redaction events".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "field_type"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ============================================================================
        // 12. 系统指标 (2个 Gauge)
        // ============================================================================

        registry.register(MetricMetadata {
            name: "orthic_gateway_active_requests_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "In-flight requests".into(),
            labels: vec!["org_id", "workspace_id", "provider"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

        registry.register(MetricMetadata {
            name: "orthic_gateway_active_connections_gauge".into(),
            metric_type: MetricType::Gauge,
            description: "Active connections to providers".into(),
            labels: vec!["provider"]
                .into_iter().map(String::from).collect(),
            buckets: None,
        });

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

            (MetricType::Counter, "increase") => self.build_counter_increase(req, &rate_interval)?,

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
        filters.insert("quantile".to_string(), FilterValue::Single(quantile.to_string()));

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
                .map(|(k, v)| match v {
                    FilterValue::Single(val) => format!("{}=\"{}\"", k, val),
                    FilterValue::Multiple(vals) => format!("{}=~\"{}\"", k, vals.join("|")),
                })
                .collect();

            if !matchers.is_empty() {
                selector = format!("{}{{{}}}", selector, matchers.join(","));
            }
        }

        selector
    }

    fn apply_aggregation(
        &self,
        expr: &str,
        group_by: Option<&Vec<String>>,
        agg: &str,
    ) -> String {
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
            metric: "orthic_gateway_request_duration_histogram".into(),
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
            metric: "orthic_gateway_request_duration_histogram".into(),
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
            metric: "orthic_gateway_request_duration_histogram".into(),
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
            MetricRegistry::infer_type_from_name("orthic_gateway_request_duration_histogram"),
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
            metric: "orthic_gateway_request_duration_histogram".into(),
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
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q1 = builder.build(&req1).unwrap();
        assert!(q1.contains("rate(orthic_gateway_requests_total[60s])"), "场景1失败: {}", q1);

        // 场景2: Counter by provider
        let req2 = MetricsQueryRequest {
            metric: "orthic_gateway_requests_total".into(),
            aggregation: "rate".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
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
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q3 = builder.build(&req3).unwrap();
        assert!(q3.contains("increase(orthic_gateway_requests_total[60s])"), "场景3失败: {}", q3);

        // 场景4: Gauge avg (使用新命名 _gauge 后缀)
        let req4 = MetricsQueryRequest {
            metric: "orthic_gateway_active_connections_gauge".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
            step: None,
            limit: None,
            order_by: None,
        };
        let q4 = builder.build(&req4).unwrap();
        assert_eq!(q4, "avg(orthic_gateway_active_connections_gauge)", "场景4失败: {}", q4);

        // 场景5: Gauge by provider
        let req5 = MetricsQueryRequest {
            metric: "orthic_gateway_active_connections_gauge".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
            step: None,
            limit: None,
            order_by: None,
        };
        let q5 = builder.build(&req5).unwrap();
        assert_eq!(q5, "avg by (provider) (orthic_gateway_active_connections_gauge)", "场景5失败: {}", q5);

        // 场景6: Histogram p99 (使用新命名 _histogram 后缀)
        let req6 = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_histogram".into(),
            aggregation: "p99".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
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
            metric: "orthic_gateway_request_duration_histogram".into(),
            aggregation: "p99".into(),
            distinct_by: None,
            group_by: Some(vec!["provider".into()]),
            filters: None,
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q7 = builder.build(&req7).unwrap();
        assert!(q7.contains("histogram_quantile(0.99"), "场景7失败: {}", q7);
        assert!(q7.contains("sum by (le,provider)"), "场景7失败: {}", q7);

        // 场景8: Histogram avg
        let req8 = MetricsQueryRequest {
            metric: "orthic_gateway_request_duration_histogram".into(),
            aggregation: "avg".into(),
            distinct_by: None,
            group_by: None,
            filters: None,
            time_range: TimeRange { start: "now-1h".into(), end: "now".into() },
            step: Some("1m".into()),
            limit: None,
            order_by: None,
        };
        let q8 = builder.build(&req8).unwrap();
        assert!(q8.contains("_sum[60s]"), "场景8失败 - 缺少 _sum: {}", q8);
        assert!(q8.contains("_count[60s]"), "场景8失败 - 缺少 _count: {}", q8);
        assert!(q8.contains(") / ("), "场景8失败 - 缺少除法: {}", q8);
    }
}
