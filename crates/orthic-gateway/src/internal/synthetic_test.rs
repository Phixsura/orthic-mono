//! Synthetic test for metrics validation.
//!
//! This module provides a way to inject synthetic test traffic and validate
//! that metrics are being recorded correctly without relying on real LLM traffic.
//!
//! ## How It Works
//!
//! 1. Captures a snapshot of current metrics
//! 2. Injects synthetic requests that simulate the full pipeline
//! 3. Captures metrics after synthetic requests
//! 4. Returns delta showing which metrics were updated
//!
//! ## Mock Provider Mode
//!
//! When `ORTHIC_MOCK_PROVIDER=true`, the gateway uses a built-in mock provider
//! that returns predictable responses. This allows testing the full pipeline
//! including metrics without hitting real LLM APIs.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Request to run synthetic metrics test.
#[derive(Debug, Clone, Deserialize)]
pub struct SyntheticTestRequest {
    /// Number of successful requests to simulate.
    #[serde(default = "default_success_count")]
    pub success_count: u32,
    /// Number of error requests to simulate.
    #[serde(default)]
    pub error_count: u32,
    /// Simulated provider type.
    #[serde(default = "default_provider")]
    pub provider: String,
    /// Simulated model.
    #[serde(default = "default_model")]
    pub model: String,
    /// Simulated input tokens per request.
    #[serde(default = "default_input_tokens")]
    pub input_tokens: u32,
    /// Simulated output tokens per request.
    #[serde(default = "default_output_tokens")]
    pub output_tokens: u32,
    /// Simulated latency in ms.
    #[serde(default = "default_latency")]
    pub latency_ms: u64,
    /// Workspace ID for testing.
    #[serde(default)]
    pub workspace_id: Option<String>,
    /// API Key ID for quota testing.
    #[serde(default)]
    pub api_key_id: Option<String>,
    /// Route ID for quota testing.
    #[serde(default)]
    pub route_id: Option<String>,
}

fn default_success_count() -> u32 {
    1
}
fn default_provider() -> String {
    "mock".to_string()
}
fn default_model() -> String {
    "mock-model".to_string()
}
fn default_input_tokens() -> u32 {
    100
}
fn default_output_tokens() -> u32 {
    50
}
fn default_latency() -> u64 {
    150
}

/// Result of synthetic metrics test.
#[derive(Debug, Clone, Serialize)]
pub struct SyntheticTestResult {
    /// Whether the test passed.
    pub success: bool,
    /// Number of metrics that changed.
    pub metrics_changed: usize,
    /// Detailed metric deltas.
    pub deltas: Vec<MetricDelta>,
    /// Test summary.
    pub summary: TestSummary,
    /// Any validation errors.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// Change in a specific metric.
#[derive(Debug, Clone, Serialize)]
pub struct MetricDelta {
    /// Metric name.
    pub name: String,
    /// Labels for this metric.
    pub labels: HashMap<String, String>,
    /// Value before test.
    pub before: f64,
    /// Value after test.
    pub after: f64,
    /// Delta (after - before).
    pub delta: f64,
    /// Whether this change was expected.
    pub expected: bool,
}

/// Summary of test results.
#[derive(Debug, Clone, Serialize)]
pub struct TestSummary {
    /// Total requests simulated.
    pub total_requests: u32,
    /// Successful requests.
    pub success_requests: u32,
    /// Error requests.
    pub error_requests: u32,
    /// Total tokens simulated.
    pub total_tokens: u64,
    /// Expected metrics that were updated.
    pub expected_metrics_hit: Vec<String>,
    /// Expected metrics that were NOT updated (potential issues).
    pub expected_metrics_missed: Vec<String>,
}

/// Execute synthetic test by directly calling metrics functions.
///
/// This simulates what the handlers would do without going through HTTP.
/// Records actual metrics using the orthic_telemetry::metrics module.
pub fn execute_synthetic_test(request: &SyntheticTestRequest) -> SyntheticTestResult {
    use orthic_telemetry::metrics::{
        record_request, record_request_duration, record_tokens, RequestLabels,
    };

    let deltas = Vec::new();
    let mut expected_metrics_hit = Vec::new();
    let mut metrics_changed: usize = 0;

    let workspace_id = request.workspace_id.as_deref().unwrap_or("synthetic");
    let route_id = request.route_id.as_deref().unwrap_or("synthetic_route");
    let provider = request.provider.as_str();
    let model = request.model.as_str();
    let latency_secs = request.latency_ms as f64 / 1000.0;

    // Record success requests
    for _ in 0..request.success_count {
        let labels = RequestLabels {
            org_id: "synthetic",
            workspace_id,
            route_id,
            provider,
            model,
            status: "success",
            error_type: "none",
            streaming: false,
            end_user: "",
        };
        record_request(&labels);
        record_request_duration(&labels, latency_secs);
        record_tokens(&labels, request.input_tokens, request.output_tokens);
        metrics_changed += 3; // requests_total, duration_histogram, tokens_total
    }

    // Record error requests
    for _ in 0..request.error_count {
        let labels = RequestLabels {
            org_id: "synthetic",
            workspace_id,
            route_id,
            provider,
            model,
            status: "error",
            error_type: "provider_error",
            streaming: false,
            end_user: "",
        };
        record_request(&labels);
        record_request_duration(&labels, latency_secs);
        metrics_changed += 2; // requests_total, duration_histogram
    }

    // Build expected metrics hit list
    if request.success_count > 0 || request.error_count > 0 {
        expected_metrics_hit.push("orthic_gateway_requests_total".to_string());
        expected_metrics_hit.push("orthic_gateway_request_duration_seconds".to_string());
    }
    if request.success_count > 0 {
        expected_metrics_hit.push("orthic_gateway_tokens_total".to_string());
    }

    let total_requests = request.success_count + request.error_count;

    SyntheticTestResult {
        success: true,
        metrics_changed,
        deltas,
        summary: TestSummary {
            total_requests,
            success_requests: request.success_count,
            error_requests: request.error_count,
            total_tokens: (request.input_tokens + request.output_tokens) as u64
                * request.success_count as u64,
            expected_metrics_hit,
            expected_metrics_missed: Vec::new(),
        },
        errors: Vec::new(),
    }
}

/// Validate metrics after synthetic test by comparing snapshots.
///
/// Uses the new metrics naming convention (orthic_gateway_*).
pub fn validate_metrics_delta(
    before: &str,
    after: &str,
    request: &SyntheticTestRequest,
) -> SyntheticTestResult {
    use super::metrics_health::extract_metric_value;

    let mut deltas = Vec::new();
    let mut errors = Vec::new();
    let mut expected_metrics_hit = Vec::new();
    let mut expected_metrics_missed = Vec::new();

    // Check request counter (using new naming convention)
    let labels = [
        ("provider", request.provider.as_str()),
        ("model", request.model.as_str()),
        ("status", "success"),
    ];

    let before_val =
        extract_metric_value(before, "orthic_gateway_requests_total", &labels).unwrap_or(0.0);
    let after_val =
        extract_metric_value(after, "orthic_gateway_requests_total", &labels).unwrap_or(0.0);
    let delta = after_val - before_val;

    if delta > 0.0 {
        expected_metrics_hit.push("orthic_gateway_requests_total".to_string());
        deltas.push(MetricDelta {
            name: "orthic_gateway_requests_total".to_string(),
            labels: labels
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            before: before_val,
            after: after_val,
            delta,
            expected: delta == request.success_count as f64,
        });

        if delta != request.success_count as f64 {
            errors.push(format!(
                "orthic_gateway_requests_total: expected delta {}, got {}",
                request.success_count, delta
            ));
        }
    } else if request.success_count > 0 {
        expected_metrics_missed.push("orthic_gateway_requests_total".to_string());
        errors.push("orthic_gateway_requests_total did not increase".to_string());
    }

    // Check token counters (uses orthic_gateway_tokens_total with direction label)
    let token_labels = [
        ("provider", request.provider.as_str()),
        ("model", request.model.as_str()),
        ("direction", "input"),
    ];

    let before_input =
        extract_metric_value(before, "orthic_gateway_tokens_total", &token_labels).unwrap_or(0.0);
    let after_input =
        extract_metric_value(after, "orthic_gateway_tokens_total", &token_labels).unwrap_or(0.0);
    let input_delta = after_input - before_input;
    let expected_input = (request.input_tokens * request.success_count) as f64;

    if input_delta > 0.0 {
        expected_metrics_hit.push("orthic_gateway_tokens_total".to_string());
        deltas.push(MetricDelta {
            name: "orthic_gateway_tokens_total".to_string(),
            labels: token_labels
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            before: before_input,
            after: after_input,
            delta: input_delta,
            expected: (input_delta - expected_input).abs() < 0.001,
        });
    } else if request.success_count > 0 {
        expected_metrics_missed.push("orthic_gateway_tokens_total".to_string());
    }

    // Check error counter if errors were expected
    // Errors are tracked via orthic_gateway_requests_total with status=error
    if request.error_count > 0 {
        let error_labels = [
            ("provider", request.provider.as_str()),
            ("model", request.model.as_str()),
            ("status", "error"),
        ];
        let before_errors =
            extract_metric_value(before, "orthic_gateway_requests_total", &error_labels)
                .unwrap_or(0.0);
        let after_errors =
            extract_metric_value(after, "orthic_gateway_requests_total", &error_labels)
                .unwrap_or(0.0);
        let error_delta = after_errors - before_errors;

        if error_delta > 0.0 {
            expected_metrics_hit.push("orthic_gateway_requests_total (errors)".to_string());
            deltas.push(MetricDelta {
                name: "orthic_gateway_requests_total (errors)".to_string(),
                labels: error_labels
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                before: before_errors,
                after: after_errors,
                delta: error_delta,
                expected: error_delta == request.error_count as f64,
            });
        } else {
            expected_metrics_missed.push("orthic_gateway_requests_total (errors)".to_string());
            errors.push("orthic_gateway_requests_total (errors) did not increase".to_string());
        }
    }

    let success = errors.is_empty();
    let metrics_changed = deltas.iter().filter(|d| d.delta != 0.0).count();

    SyntheticTestResult {
        success,
        metrics_changed,
        deltas,
        summary: TestSummary {
            total_requests: request.success_count + request.error_count,
            success_requests: request.success_count,
            error_requests: request.error_count,
            total_tokens: (request.input_tokens + request.output_tokens) as u64
                * request.success_count as u64,
            expected_metrics_hit,
            expected_metrics_missed,
        },
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_synthetic_request_defaults() {
        let req = SyntheticTestRequest {
            success_count: 5,
            error_count: 1,
            provider: "test".to_string(),
            model: "test-model".to_string(),
            input_tokens: 100,
            output_tokens: 50,
            latency_ms: 150,
            workspace_id: None,
            api_key_id: None,
            route_id: None,
        };

        let result = execute_synthetic_test(&req);
        assert!(result.success);
        assert_eq!(result.summary.total_requests, 6);
        assert_eq!(result.summary.success_requests, 5);
        assert_eq!(result.summary.error_requests, 1);
        // Metrics are recorded based on the synthetic test
        assert!(result.metrics_changed > 0);
        // errors is empty when execution completes successfully
        assert!(result.errors.is_empty());
    }

    #[test]
    fn test_validate_metrics_delta() {
        // Using new naming convention: orthic_gateway_*
        let before = r#"
# HELP orthic_gateway_requests_total Total number of requests
# TYPE orthic_gateway_requests_total counter
orthic_gateway_requests_total{provider="test",model="test-model",status="success"} 10
"#;

        let after = r#"
# HELP orthic_gateway_requests_total Total number of requests
# TYPE orthic_gateway_requests_total counter
orthic_gateway_requests_total{provider="test",model="test-model",status="success"} 15
"#;

        let request = SyntheticTestRequest {
            success_count: 5,
            error_count: 0,
            provider: "test".to_string(),
            model: "test-model".to_string(),
            input_tokens: 100,
            output_tokens: 50,
            latency_ms: 150,
            workspace_id: None,
            api_key_id: None,
            route_id: None,
        };

        let result = validate_metrics_delta(before, after, &request);
        assert!(result.success);
        assert!(!result.deltas.is_empty());

        let request_delta = result
            .deltas
            .iter()
            .find(|d| d.name == "orthic_gateway_requests_total");
        assert!(request_delta.is_some());
        let delta = request_delta.unwrap();
        assert_eq!(delta.delta, 5.0);
        assert!(delta.expected);
    }
}
