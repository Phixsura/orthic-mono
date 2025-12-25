//! Prometheus metrics endpoint.
//!
//! Provides HTTP endpoint for Prometheus metrics scraping.

use axum::{
    http::{header::CONTENT_TYPE, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use metrics::{counter, describe_counter, describe_gauge, describe_histogram, gauge, histogram};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use std::sync::OnceLock;

/// Global Prometheus handle.
static PROMETHEUS_HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();

/// Initialize Prometheus metrics recorder.
///
/// This should be called once at application startup before recording any metrics.
/// Returns the handle for rendering metrics, or None if already initialized.
pub fn init_metrics() -> Option<PrometheusHandle> {
    let builder = PrometheusBuilder::new();
    let handle = builder
        .install_recorder()
        .expect("failed to install Prometheus recorder");

    // Register metric descriptions
    register_metric_descriptions();

    PROMETHEUS_HANDLE.set(handle.clone()).ok()?;
    Some(handle)
}

/// Get the Prometheus handle, initializing if necessary.
pub fn get_prometheus_handle() -> &'static PrometheusHandle {
    PROMETHEUS_HANDLE.get_or_init(|| {
        let builder = PrometheusBuilder::new();
        let handle = builder
            .install_recorder()
            .expect("failed to install Prometheus recorder");
        register_metric_descriptions();
        handle
    })
}

/// Register metric descriptions for documentation.
fn register_metric_descriptions() {
    // Auth metrics
    describe_counter!(
        "orthic_user_auth_login_total",
        "Total number of login attempts"
    );
    describe_counter!(
        "orthic_user_auth_login_success_total",
        "Total number of successful logins"
    );
    describe_counter!(
        "orthic_user_auth_login_failure_total",
        "Total number of failed logins"
    );
    describe_counter!(
        "orthic_user_auth_logout_total",
        "Total number of logout operations"
    );
    describe_counter!(
        "orthic_user_auth_token_refresh_total",
        "Total number of token refresh operations"
    );
    describe_counter!(
        "orthic_user_auth_mfa_verify_total",
        "Total number of MFA verification attempts"
    );
    describe_counter!(
        "orthic_user_auth_password_reset_total",
        "Total number of password reset requests"
    );

    // Session metrics
    describe_gauge!(
        "orthic_user_sessions_active",
        "Number of active sessions"
    );
    describe_counter!(
        "orthic_user_sessions_created_total",
        "Total number of sessions created"
    );
    describe_counter!(
        "orthic_user_sessions_revoked_total",
        "Total number of sessions revoked"
    );

    // Request metrics
    describe_histogram!(
        "orthic_user_http_request_duration_seconds",
        "HTTP request duration in seconds"
    );
    describe_counter!(
        "orthic_user_http_requests_total",
        "Total number of HTTP requests"
    );

    // User metrics
    describe_gauge!("orthic_user_users_total", "Total number of users");
    describe_counter!(
        "orthic_user_users_created_total",
        "Total number of users created"
    );
}

/// Record a login attempt.
pub fn record_login_attempt(success: bool, method: &str) {
    counter!("orthic_user_auth_login_total", "method" => method.to_string()).increment(1);
    if success {
        counter!("orthic_user_auth_login_success_total", "method" => method.to_string())
            .increment(1);
    } else {
        counter!("orthic_user_auth_login_failure_total", "method" => method.to_string())
            .increment(1);
    }
}

/// Record a logout.
pub fn record_logout() {
    counter!("orthic_user_auth_logout_total").increment(1);
}

/// Record a token refresh.
pub fn record_token_refresh(success: bool) {
    counter!("orthic_user_auth_token_refresh_total", "success" => success.to_string()).increment(1);
}

/// Record an MFA verification attempt.
pub fn record_mfa_verify(success: bool) {
    counter!("orthic_user_auth_mfa_verify_total", "success" => success.to_string()).increment(1);
}

/// Record a password reset request.
pub fn record_password_reset_request() {
    counter!("orthic_user_auth_password_reset_total").increment(1);
}

/// Update active session count.
pub fn set_active_sessions(count: u64) {
    gauge!("orthic_user_sessions_active").set(count as f64);
}

/// Record a session creation.
pub fn record_session_created() {
    counter!("orthic_user_sessions_created_total").increment(1);
}

/// Record a session revocation.
pub fn record_session_revoked() {
    counter!("orthic_user_sessions_revoked_total").increment(1);
}

/// Record an HTTP request.
pub fn record_http_request(method: &str, path: &str, status: u16, duration_secs: f64) {
    let status_class = match status {
        200..=299 => "2xx",
        300..=399 => "3xx",
        400..=499 => "4xx",
        500..=599 => "5xx",
        _ => "other",
    };

    counter!(
        "orthic_user_http_requests_total",
        "method" => method.to_string(),
        "path" => path.to_string(),
        "status" => status_class.to_string()
    )
    .increment(1);

    histogram!(
        "orthic_user_http_request_duration_seconds",
        "method" => method.to_string(),
        "path" => path.to_string()
    )
    .record(duration_secs);
}

/// Set total user count.
pub fn set_user_count(count: u64) {
    gauge!("orthic_user_users_total").set(count as f64);
}

/// Record a user creation.
pub fn record_user_created() {
    counter!("orthic_user_users_created_total").increment(1);
}

/// Metrics endpoint handler.
///
/// Returns Prometheus-format metrics text.
async fn metrics_handler() -> Response {
    let handle = get_prometheus_handle();
    let metrics = handle.render();

    (
        StatusCode::OK,
        [(CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")],
        metrics,
    )
        .into_response()
}

/// Build metrics routes.
///
/// Routes:
/// - `GET /metrics` - Prometheus metrics endpoint
pub fn metrics_routes() -> Router {
    Router::new().route("/metrics", get(metrics_handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_login_attempt_success() {
        // Just verify no panic - actual metrics require initialized recorder
        record_login_attempt(true, "password");
    }

    #[test]
    fn test_record_login_attempt_failure() {
        record_login_attempt(false, "password");
    }

    #[test]
    fn test_record_logout() {
        record_logout();
    }

    #[test]
    fn test_record_token_refresh() {
        record_token_refresh(true);
        record_token_refresh(false);
    }

    #[test]
    fn test_record_mfa_verify() {
        record_mfa_verify(true);
        record_mfa_verify(false);
    }

    #[test]
    fn test_record_http_request() {
        record_http_request("GET", "/health", 200, 0.001);
        record_http_request("POST", "/auth/login", 401, 0.05);
    }
}
