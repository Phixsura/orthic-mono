//! Prometheus metrics for Airlock Gateway.
//!
//! Provides pre-defined metrics for:
//! - Request latency distribution
//! - Provider error rates
//! - Quota usage
//! - Credit balance alerts
//!
//! # Example
//!
//! ```rust,ignore
//! use orthic_telemetry::metrics::{init_metrics, record_request};
//!
//! // Initialize metrics server on port 9090
//! init_metrics("0.0.0.0:9090");
//!
//! // Record a request
//! record_request("openai", "gpt-4", 150, true);
//! ```

use metrics::{counter, gauge, histogram};
use metrics_exporter_prometheus::PrometheusBuilder;
use std::net::SocketAddr;

/// Metric names as constants for consistency.
pub mod names {
    // Request metrics
    pub const REQUEST_TOTAL: &str = "airlock_requests_total";
    pub const REQUEST_DURATION: &str = "airlock_request_duration_seconds";
    pub const REQUEST_TOKENS_INPUT: &str = "airlock_request_tokens_input";
    pub const REQUEST_TOKENS_OUTPUT: &str = "airlock_request_tokens_output";

    // Provider metrics
    pub const PROVIDER_REQUESTS: &str = "airlock_provider_requests_total";
    pub const PROVIDER_ERRORS: &str = "airlock_provider_errors_total";
    pub const PROVIDER_LATENCY: &str = "airlock_provider_latency_seconds";

    // Quota metrics
    pub const QUOTA_USAGE_RPM: &str = "airlock_quota_usage_rpm";
    pub const QUOTA_USAGE_TPM: &str = "airlock_quota_usage_tpm";
    pub const QUOTA_USAGE_RPD: &str = "airlock_quota_usage_rpd";
    pub const QUOTA_USAGE_TPD: &str = "airlock_quota_usage_tpd";
    pub const QUOTA_EXCEEDED: &str = "airlock_quota_exceeded_total";

    // Credit metrics
    pub const CREDIT_BALANCE: &str = "airlock_credit_balance";
    pub const CREDIT_CONSUMED: &str = "airlock_credit_consumed_total";

    // Connection metrics
    pub const ACTIVE_CONNECTIONS: &str = "airlock_active_connections";
    pub const STREAM_CONNECTIONS: &str = "airlock_stream_connections";
}

/// Initialize Prometheus metrics exporter.
///
/// Starts an HTTP server that exposes metrics at `/metrics`.
///
/// # Arguments
/// * `addr` - Socket address to bind (e.g., "0.0.0.0:9090")
///
/// # Example
/// ```rust,ignore
/// init_metrics("0.0.0.0:9090");
/// ```
pub fn init_metrics(addr: &str) -> Result<(), Box<dyn std::error::Error>> {
    let addr: SocketAddr = addr.parse()?;

    PrometheusBuilder::new()
        .with_http_listener(addr)
        .install()?;

    // Register metrics with descriptions
    metrics::describe_counter!(names::REQUEST_TOTAL, "Total number of requests processed");
    metrics::describe_histogram!(
        names::REQUEST_DURATION,
        metrics::Unit::Seconds,
        "Request duration in seconds"
    );
    metrics::describe_counter!(names::PROVIDER_ERRORS, "Total number of provider errors");
    metrics::describe_gauge!(
        names::CREDIT_BALANCE,
        metrics::Unit::Count,
        "Current credit balance"
    );

    Ok(())
}

/// Record a completed request.
///
/// # Arguments
/// * `provider` - Provider name (e.g., "openai")
/// * `model` - Model name (e.g., "gpt-4")
/// * `duration_ms` - Request duration in milliseconds
/// * `success` - Whether the request succeeded
pub fn record_request(provider: &str, model: &str, duration_ms: u64, success: bool) {
    let status = if success { "success" } else { "error" };
    let duration_secs = duration_ms as f64 / 1000.0;

    counter!(names::REQUEST_TOTAL, "provider" => provider.to_string(), "model" => model.to_string(), "status" => status).increment(1);
    histogram!(names::REQUEST_DURATION, "provider" => provider.to_string(), "model" => model.to_string()).record(duration_secs);
}

/// Record token usage.
///
/// # Arguments
/// * `provider` - Provider name
/// * `model` - Model name
/// * `input_tokens` - Number of input tokens
/// * `output_tokens` - Number of output tokens
pub fn record_tokens(provider: &str, model: &str, input_tokens: u32, output_tokens: u32) {
    counter!(names::REQUEST_TOKENS_INPUT, "provider" => provider.to_string(), "model" => model.to_string())
        .increment(input_tokens as u64);
    counter!(names::REQUEST_TOKENS_OUTPUT, "provider" => provider.to_string(), "model" => model.to_string())
        .increment(output_tokens as u64);
}

/// Record provider error.
///
/// # Arguments
/// * `provider` - Provider name
/// * `error_type` - Error type (e.g., "timeout", "rate_limit", "server_error")
pub fn record_provider_error(provider: &str, error_type: &str) {
    counter!(names::PROVIDER_ERRORS, "provider" => provider.to_string(), "error_type" => error_type.to_string())
        .increment(1);
}

/// Record provider latency.
///
/// # Arguments
/// * `provider` - Provider name
/// * `duration_ms` - Latency in milliseconds
pub fn record_provider_latency(provider: &str, duration_ms: u64) {
    let duration_secs = duration_ms as f64 / 1000.0;
    histogram!(names::PROVIDER_LATENCY, "provider" => provider.to_string()).record(duration_secs);
}

/// Update quota usage gauge.
///
/// # Arguments
/// * `endpoint_id` - Endpoint ID
/// * `metric_type` - Quota type ("rpm", "tpm", "rpd", "tpd")
/// * `current` - Current usage
/// * `limit` - Quota limit
pub fn update_quota_usage(endpoint_id: &str, metric_type: &str, current: u64, limit: u64) {
    let ratio = if limit > 0 {
        current as f64 / limit as f64
    } else {
        0.0
    };

    match metric_type {
        "rpm" => {
            gauge!(names::QUOTA_USAGE_RPM, "endpoint_id" => endpoint_id.to_string()).set(ratio)
        }
        "tpm" => {
            gauge!(names::QUOTA_USAGE_TPM, "endpoint_id" => endpoint_id.to_string()).set(ratio)
        }
        "rpd" => {
            gauge!(names::QUOTA_USAGE_RPD, "endpoint_id" => endpoint_id.to_string()).set(ratio)
        }
        "tpd" => {
            gauge!(names::QUOTA_USAGE_TPD, "endpoint_id" => endpoint_id.to_string()).set(ratio)
        }
        _ => {}
    }
}

/// Record quota exceeded event.
///
/// # Arguments
/// * `endpoint_id` - Endpoint ID
/// * `quota_type` - Quota type that was exceeded
pub fn record_quota_exceeded(endpoint_id: &str, quota_type: &str) {
    counter!(names::QUOTA_EXCEEDED, "endpoint_id" => endpoint_id.to_string(), "quota_type" => quota_type.to_string())
        .increment(1);
}

/// Update credit balance gauge.
///
/// # Arguments
/// * `organization_id` - Organization ID
/// * `balance` - Current balance in cents
pub fn update_credit_balance(organization_id: &str, balance: i64) {
    gauge!(names::CREDIT_BALANCE, "organization_id" => organization_id.to_string())
        .set(balance as f64);
}

/// Record credit consumption.
///
/// # Arguments
/// * `organization_id` - Organization ID
/// * `amount` - Amount consumed in cents
pub fn record_credit_consumed(organization_id: &str, amount: u64) {
    counter!(names::CREDIT_CONSUMED, "organization_id" => organization_id.to_string())
        .increment(amount);
}

/// Update active connections gauge.
///
/// # Arguments
/// * `count` - Current number of active connections
pub fn update_active_connections(count: i64) {
    gauge!(names::ACTIVE_CONNECTIONS).set(count as f64);
}

/// Update streaming connections gauge.
///
/// # Arguments
/// * `count` - Current number of streaming connections
pub fn update_stream_connections(count: i64) {
    gauge!(names::STREAM_CONNECTIONS).set(count as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_request() {
        // Just test that it doesn't panic
        record_request("openai", "gpt-4", 150, true);
        record_request("anthropic", "claude-3", 200, false);
    }

    #[test]
    fn test_record_tokens() {
        record_tokens("openai", "gpt-4", 100, 50);
    }

    #[test]
    fn test_quota_usage() {
        update_quota_usage("ep_123", "rpm", 30, 60);
        record_quota_exceeded("ep_123", "rpm");
    }
}
