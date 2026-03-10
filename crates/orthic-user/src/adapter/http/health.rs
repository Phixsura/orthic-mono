//! Health and readiness endpoints.
//!
//! Provides Kubernetes-compatible health check endpoints:
//! - `/health` - Liveness probe (service is running)
//! - `/ready` - Readiness probe (service can accept traffic)

use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::get, Json, Router};
use serde::Serialize;

use super::AppState;

/// Health status response.
#[derive(Debug, Clone, Serialize)]
pub struct HealthStatus {
    /// Service status.
    pub status: String,

    /// Service version.
    pub version: String,

    /// Uptime in seconds (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uptime_secs: Option<u64>,
}

impl Default for HealthStatus {
    fn default() -> Self {
        Self {
            status: "healthy".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_secs: None,
        }
    }
}

/// Readiness status response.
#[derive(Debug, Clone, Serialize)]
pub struct ReadyStatus {
    /// Overall readiness status.
    pub ready: bool,

    /// Individual component checks.
    pub checks: ReadyChecks,
}

/// Individual component readiness checks.
#[derive(Debug, Clone, Serialize)]
pub struct ReadyChecks {
    /// Database connection status.
    pub database: CheckStatus,

    /// Redis connection status (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redis: Option<CheckStatus>,
}

/// Individual check status.
#[derive(Debug, Clone, Serialize)]
pub struct CheckStatus {
    /// Whether the check passed.
    pub ok: bool,

    /// Optional error message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,

    /// Response time in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}

impl CheckStatus {
    /// Create a successful check status.
    pub fn ok() -> Self {
        Self {
            ok: true,
            error: None,
            latency_ms: None,
        }
    }

    /// Create a successful check status with latency.
    pub fn ok_with_latency(latency_ms: u64) -> Self {
        Self {
            ok: true,
            error: None,
            latency_ms: Some(latency_ms),
        }
    }

    /// Create a failed check status.
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(error.into()),
            latency_ms: None,
        }
    }
}

/// Health check handler (liveness probe).
///
/// Returns 200 OK if the service is running.
async fn health_handler() -> impl IntoResponse {
    Json(HealthStatus::default())
}

/// Readiness check handler (readiness probe).
///
/// Returns 200 OK if the service can accept traffic.
/// Returns 503 Service Unavailable if any critical dependency is down.
async fn ready_handler(State(state): State<AppState>) -> impl IntoResponse {
    let db_check = match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => CheckStatus::ok(),
        Err(e) => CheckStatus::failed(e.to_string()),
    };

    let ready = db_check.ok;
    let status = ReadyStatus {
        ready,
        checks: ReadyChecks {
            database: db_check,
            redis: None,
        },
    };

    if status.ready {
        (StatusCode::OK, Json(status))
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, Json(status))
    }
}

/// Build health check routes.
///
/// Returns a router with:
/// - `GET /health` - Liveness probe
/// - `GET /ready` - Readiness probe (checks database connectivity)
pub fn health_routes(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/ready", get(ready_handler))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_health_status_default() {
        let status = HealthStatus::default();
        assert_eq!(status.status, "healthy");
        assert!(!status.version.is_empty());
    }

    #[test]
    fn test_check_status_ok() {
        let check = CheckStatus::ok();
        assert!(check.ok);
        assert!(check.error.is_none());
    }

    #[test]
    fn test_check_status_ok_with_latency() {
        let check = CheckStatus::ok_with_latency(42);
        assert!(check.ok);
        assert_eq!(check.latency_ms, Some(42));
    }

    #[test]
    fn test_check_status_failed() {
        let check = CheckStatus::failed("connection timeout");
        assert!(!check.ok);
        assert_eq!(check.error, Some("connection timeout".to_string()));
    }

    #[test]
    fn test_ready_status_serialization() {
        let status = ReadyStatus {
            ready: true,
            checks: ReadyChecks {
                database: CheckStatus::ok_with_latency(5),
                redis: Some(CheckStatus::ok_with_latency(2)),
            },
        };

        let json = serde_json::to_string(&status).unwrap();
        assert!(json.contains("\"ready\":true"));
        assert!(json.contains("\"database\""));
        assert!(json.contains("\"redis\""));
    }
}
