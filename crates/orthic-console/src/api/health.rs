//! Health check endpoints.
//!
//! Provides endpoints for service health monitoring:
//! - `/health` - Simple health check (liveness probe)
//! - `/ready` - Readiness check (includes database and Redis connectivity)

use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::get, Json, Router};
use serde::Serialize;
use std::sync::Arc;

use crate::state::AppState;

/// Health check response (liveness probe).
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HealthResponse {
    pub status: &'static str,
    pub version: &'static str,
    pub service: &'static str,
}

/// Readiness check response.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReadyResponse {
    pub status: &'static str,
    pub database: DependencyStatus,
    pub redis: DependencyStatus,
}

/// Dependency connectivity status.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DependencyStatus {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Simple health check handler.
///
/// Returns 200 OK if the service is running.
/// Does not check dependencies.
#[cfg_attr(feature = "openapi", utoipa::path(
    get,
    path = "/health",
    tag = "health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse)
    )
))]
pub async fn health_check() -> impl IntoResponse {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        service: "orthic-console",
    })
}

/// Readiness check handler (readiness probe).
///
/// Returns 200 OK if the service is ready to accept requests.
/// Checks database and Redis connectivity.
///
/// Service is considered ready only when ALL dependencies are healthy:
/// - PostgreSQL: required
/// - Redis: required (for Console → Gateway cache invalidation)
#[cfg_attr(feature = "openapi", utoipa::path(
    get,
    path = "/ready",
    tag = "health",
    responses(
        (status = 200, description = "Service is ready", body = ReadyResponse),
        (status = 503, description = "Service is not ready", body = ReadyResponse)
    )
))]
pub async fn ready_check(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    // Check database connectivity
    let db_status = match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => DependencyStatus {
            connected: true,
            error: None,
        },
        Err(e) => DependencyStatus {
            connected: false,
            error: Some(e.to_string()),
        },
    };

    // Check Redis connectivity via cache invalidator
    let redis_status = match state.cache_invalidator.ping().await {
        Ok(()) => DependencyStatus {
            connected: true,
            error: None,
        },
        Err(e) => DependencyStatus {
            connected: false,
            error: Some(e),
        },
    };

    // Service is ready only when all dependencies are healthy
    let all_healthy = db_status.connected && redis_status.connected;
    let status = if all_healthy {
        "ok"
    } else {
        "degraded"
    };
    let status_code = if all_healthy {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (
        status_code,
        Json(ReadyResponse {
            status,
            database: db_status,
            redis: redis_status,
        }),
    )
}

/// Build health check routes.
pub fn health_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/health", get(health_check))
        .route("/ready", get(ready_check))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_health_endpoint() {
        let app = Router::new().route("/health", get(health_check));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
