//! Metrics health check endpoint.
//!
//! Reports which metrics are being recorded and their current state.

use serde::Serialize;
use std::collections::HashMap;

/// Metric status information.
#[derive(Debug, Clone, Serialize)]
pub struct MetricStatus {
    /// Metric name.
    pub name: String,
    /// Metric type (counter, gauge, histogram).
    pub metric_type: String,
    /// Whether this metric has received any data.
    pub has_data: bool,
    /// Sample count (for histograms) or current value.
    pub sample_count: u64,
    /// Last update time (Unix timestamp).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_updated: Option<i64>,
}

/// Metrics health response.
#[derive(Debug, Clone, Serialize)]
pub struct MetricsHealthResponse {
    /// Overall health status.
    pub status: String,
    /// Total number of registered metrics.
    pub total_metrics: usize,
    /// Number of metrics with data.
    pub active_metrics: usize,
    /// Individual metric status.
    pub metrics: Vec<MetricStatus>,
    /// Metrics grouped by category.
    pub by_category: HashMap<String, CategorySummary>,
}

/// Summary for a metric category.
#[derive(Debug, Clone, Serialize)]
pub struct CategorySummary {
    /// Total metrics in this category.
    pub total: usize,
    /// Metrics with data.
    pub active: usize,
    /// List of metric names.
    pub names: Vec<String>,
}

/// Parse Prometheus metrics text format and extract metric status.
///
/// Uses metric names from orthic_telemetry::metrics module.
pub fn parse_prometheus_metrics(text: &str) -> MetricsHealthResponse {
    let mut metrics = Vec::new();
    let mut by_category: HashMap<String, CategorySummary> = HashMap::new();

    // Define expected metrics with their types and categories
    // Using naming convention from orthic_telemetry::metrics
    // Suffix convention: _total (counter), _seconds (histogram), _gauge (gauge)
    let expected_metrics = [
        // Core request metrics
        ("orthic_gateway_requests_total", "counter", "request"),
        (
            "orthic_gateway_request_duration_seconds",
            "histogram",
            "request",
        ),
        ("orthic_gateway_tokens_total", "counter", "token"),
        ("orthic_gateway_cost_micro_cents_total", "counter", "cost"),
        (
            "orthic_gateway_time_to_first_token_seconds",
            "histogram",
            "request",
        ),
        // Provider metrics
        (
            "orthic_gateway_provider_requests_total",
            "counter",
            "provider",
        ),
        (
            "orthic_gateway_provider_duration_seconds",
            "histogram",
            "provider",
        ),
        ("orthic_gateway_provider_up_gauge", "gauge", "provider"),
        // Quota metrics
        ("orthic_gateway_quota_remaining_gauge", "gauge", "quota"),
        ("orthic_gateway_quota_limit_gauge", "gauge", "quota"),
        ("orthic_gateway_quota_exceeded_total", "counter", "quota"),
        // System metrics
        (
            "orthic_gateway_active_requests_gauge",
            "gauge",
            "connection",
        ),
        (
            "orthic_gateway_active_connections_gauge",
            "gauge",
            "connection",
        ),
        // Cache metrics
        ("orthic_gateway_cache_operations_total", "counter", "cache"),
        (
            "orthic_gateway_cache_tokens_saved_total",
            "counter",
            "cache",
        ),
    ];

    for (name, metric_type, category) in expected_metrics {
        let has_data = text.contains(&format!("{} ", name))
            || text.contains(&format!("{}{{", name))
            || text.contains(&format!("{}_bucket{{", name))
            || text.contains(&format!("{}_sum{{", name))
            || text.contains(&format!("{}_count{{", name));

        let sample_count = count_samples(text, name);

        metrics.push(MetricStatus {
            name: name.to_string(),
            metric_type: metric_type.to_string(),
            has_data,
            sample_count,
            last_updated: None, // Would need additional tracking
        });

        let category_entry =
            by_category
                .entry(category.to_string())
                .or_insert_with(|| CategorySummary {
                    total: 0,
                    active: 0,
                    names: Vec::new(),
                });
        category_entry.total += 1;
        if has_data {
            category_entry.active += 1;
        }
        category_entry.names.push(name.to_string());
    }

    let active_metrics = metrics.iter().filter(|m| m.has_data).count();
    let status = if active_metrics == 0 {
        "no_data"
    } else if active_metrics < metrics.len() / 2 {
        "partial"
    } else {
        "healthy"
    };

    MetricsHealthResponse {
        status: status.to_string(),
        total_metrics: metrics.len(),
        active_metrics,
        metrics,
        by_category,
    }
}

/// Count the number of samples for a metric in Prometheus text format.
fn count_samples(text: &str, metric_name: &str) -> u64 {
    let mut count = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        // Match exact metric name or metric name with labels
        if line.starts_with(metric_name)
            && (line.len() > metric_name.len())
            && (line.as_bytes()[metric_name.len()] == b' '
                || line.as_bytes()[metric_name.len()] == b'{')
        {
            count += 1;
        }
        // Also count histogram buckets, sum, count
        let histogram_variants = [
            format!("{}_bucket{{", metric_name),
            format!("{}_sum{{", metric_name),
            format!("{}_count{{", metric_name),
        ];
        for variant in &histogram_variants {
            if line.starts_with(variant) {
                count += 1;
            }
        }
    }
    count
}

/// Extract a specific metric value from Prometheus text format.
/// Returns None if the metric is not found.
pub fn extract_metric_value(text: &str, metric_name: &str, labels: &[(&str, &str)]) -> Option<f64> {
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }

        // Check if line starts with metric name
        if !line.starts_with(metric_name) {
            continue;
        }

        // Parse labels if present
        if labels.is_empty() {
            // No labels, just parse value after metric name
            if let Some(value_str) = line.strip_prefix(metric_name) {
                if let Some(value_str) = value_str.strip_prefix(' ') {
                    if let Ok(value) = value_str.parse::<f64>() {
                        return Some(value);
                    }
                }
            }
        } else {
            // Match labels
            if let Some(label_start) = line.find('{') {
                if let Some(label_end) = line.find('}') {
                    let label_str = &line[label_start + 1..label_end];
                    let all_labels_match = labels.iter().all(|(key, value)| {
                        let pattern = format!("{}=\"{}\"", key, value);
                        label_str.contains(&pattern)
                    });

                    if all_labels_match {
                        let value_part = &line[label_end + 1..].trim();
                        if let Ok(value) = value_part.parse::<f64>() {
                            return Some(value);
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Sample metrics using new naming convention: orthic_gateway_*
    const SAMPLE_METRICS: &str = r#"
# HELP orthic_gateway_requests_total Total number of requests processed
# TYPE orthic_gateway_requests_total counter
orthic_gateway_requests_total{provider="openai",model="gpt-4",status="success"} 42
orthic_gateway_requests_total{provider="anthropic",model="claude-3",status="success"} 10
orthic_gateway_requests_total{provider="openai",model="gpt-4",status="error"} 3

# HELP orthic_gateway_latency_histogram Request latency in seconds
# TYPE orthic_gateway_latency_histogram histogram
orthic_gateway_latency_histogram_bucket{provider="openai",model="gpt-4",le="0.1"} 5
orthic_gateway_latency_histogram_bucket{provider="openai",model="gpt-4",le="0.5"} 30
orthic_gateway_latency_histogram_bucket{provider="openai",model="gpt-4",le="1"} 40
orthic_gateway_latency_histogram_bucket{provider="openai",model="gpt-4",le="+Inf"} 42
orthic_gateway_latency_histogram_sum{provider="openai",model="gpt-4"} 18.5
orthic_gateway_latency_histogram_count{provider="openai",model="gpt-4"} 42

# HELP orthic_gateway_credits_consumed_total Total credits consumed
# TYPE orthic_gateway_credits_consumed_total counter
orthic_gateway_credits_consumed_total{workspace_id="ws_123"} 15000
"#;

    #[test]
    fn test_parse_prometheus_metrics() {
        let result = parse_prometheus_metrics(SAMPLE_METRICS);

        assert_eq!(result.status, "partial");
        assert!(result.active_metrics > 0);

        // Check specific metrics
        let requests_metric = result
            .metrics
            .iter()
            .find(|m| m.name == "orthic_gateway_requests_total")
            .unwrap();
        assert!(requests_metric.has_data);
        assert_eq!(requests_metric.sample_count, 3); // 3 lines with different labels
    }

    #[test]
    fn test_extract_metric_value() {
        // Extract with labels
        let value = extract_metric_value(
            SAMPLE_METRICS,
            "orthic_gateway_requests_total",
            &[
                ("provider", "openai"),
                ("model", "gpt-4"),
                ("status", "success"),
            ],
        );
        assert_eq!(value, Some(42.0));

        // Extract with different labels
        let value = extract_metric_value(
            SAMPLE_METRICS,
            "orthic_gateway_requests_total",
            &[
                ("provider", "anthropic"),
                ("model", "claude-3"),
                ("status", "success"),
            ],
        );
        assert_eq!(value, Some(10.0));

        // Non-existent labels
        let value = extract_metric_value(
            SAMPLE_METRICS,
            "orthic_gateway_requests_total",
            &[("provider", "nonexistent")],
        );
        assert_eq!(value, None);
    }

    #[test]
    fn test_count_samples() {
        let count = count_samples(SAMPLE_METRICS, "orthic_gateway_requests_total");
        assert_eq!(count, 3);

        let count = count_samples(SAMPLE_METRICS, "orthic_gateway_latency_histogram");
        // 4 bucket + 1 sum + 1 count = 6
        assert_eq!(count, 6);
    }
}
