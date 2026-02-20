//! Auth enforcement tests for orthic-console.
//!
//! Verifies that all protected routes under /api/admin/* return 401
//! when no authentication is provided.

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tower::ServiceExt;

use orthic_console::{
    build_router,
    config::{Config, JwtAlgorithm, JwtConfig},
    middleware::JwtValidator,
    service::CacheInvalidator,
    AppState,
};

/// Create a test AppState with minimal configuration.
///
/// Uses `connect_lazy` to avoid needing an actual database connection
/// for routing tests that only check authentication.
fn create_test_state() -> Arc<AppState> {
    // Create a lazy pool that doesn't actually connect
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://localhost/orthic_test")
        .expect("failed to create lazy pool");

    // Create a JWT validator
    let jwt_config = JwtConfig {
        algorithm: JwtAlgorithm::Hs256,
        secret: Some("test-secret-key-at-least-32-bytes-long".into()),
        issuer: "orthic-user".into(),
        audience: Some("orthic".into()),
        ..Default::default()
    };
    let jwt_validator =
        JwtValidator::from_config(&jwt_config).expect("failed to create JWT validator");

    // Create a minimal config
    let config = Config::default();

    // Create a no-op cache invalidator
    let cache_invalidator = CacheInvalidator::noop();

    Arc::new(AppState::new(
        pool,
        jwt_validator,
        config,
        None, // No encryption service
        cache_invalidator,
    ))
}

/// Routes that should be protected by authentication.
/// Each tuple is (method, path).
const PROTECTED_ROUTES: &[(Method, &str)] = &[
    // API Keys
    (Method::GET, "/api/admin/keys"),
    (Method::POST, "/api/admin/keys"),
    (Method::GET, "/api/admin/keys/test-key-id"),
    (Method::PATCH, "/api/admin/keys/test-key-id"),
    (Method::DELETE, "/api/admin/keys/test-key-id"),
    (Method::POST, "/api/admin/keys/test-key-id/rotate"),
    // Billing
    (Method::GET, "/api/admin/credits"),
    (Method::POST, "/api/admin/credits/topup"),
    (Method::GET, "/api/admin/credits/transactions"),
    (Method::GET, "/api/admin/billing/invoices"),
    (Method::GET, "/api/admin/billing/invoices/test-invoice"),
    (Method::GET, "/api/admin/billing/budget"),
    // Alerts
    (Method::GET, "/api/admin/alerts/rules"),
    (Method::POST, "/api/admin/alerts/rules"),
    (Method::PATCH, "/api/admin/alerts/rules/test-rule"),
    (Method::DELETE, "/api/admin/alerts/rules/test-rule"),
    (Method::GET, "/api/admin/alerts/history"),
    // Users
    (Method::GET, "/api/admin/users"),
    (Method::POST, "/api/admin/users/invite"),
    (Method::PATCH, "/api/admin/users/test-user/role"),
    (Method::PATCH, "/api/admin/users/test-user/status"),
    // Routes
    (Method::GET, "/api/admin/routes"),
    (Method::POST, "/api/admin/routes"),
    (Method::GET, "/api/admin/routes/test-route"),
    (Method::PATCH, "/api/admin/routes/test-route"),
    (Method::DELETE, "/api/admin/routes/test-route"),
    // Providers
    (Method::GET, "/api/admin/providers"),
    (Method::POST, "/api/admin/providers"),
    (Method::GET, "/api/admin/providers/test-provider"),
    (Method::PATCH, "/api/admin/providers/test-provider"),
    (Method::DELETE, "/api/admin/providers/test-provider"),
    // Provider Keys
    (Method::GET, "/api/admin/providers/test-provider/keys"),
    (Method::POST, "/api/admin/providers/test-provider/keys"),
    // Webhooks
    (Method::GET, "/api/admin/webhooks"),
    (Method::POST, "/api/admin/webhooks"),
    (Method::GET, "/api/admin/webhooks/test-webhook"),
    (Method::PATCH, "/api/admin/webhooks/test-webhook"),
    (Method::DELETE, "/api/admin/webhooks/test-webhook"),
    // Metrics
    (Method::GET, "/api/admin/metrics/registry"),
    (Method::POST, "/api/admin/metrics/query"),
    (Method::POST, "/api/admin/metrics/batch"),
    // Dashboards
    (Method::GET, "/api/admin/dashboards"),
    (Method::POST, "/api/admin/dashboards"),
    (Method::GET, "/api/admin/dashboards/test-dashboard"),
    (Method::GET, "/api/admin/dashboard-projects"),
    (Method::POST, "/api/admin/dashboard-projects"),
    // Chat Logs
    (Method::GET, "/api/admin/chat-logs"),
    (Method::GET, "/api/admin/chat-logs/stats"),
    // Feedback
    (Method::GET, "/api/admin/feedback"),
    (Method::POST, "/api/admin/feedback"),
    // PII Rules
    (Method::GET, "/api/admin/pii-rules"),
    (Method::POST, "/api/admin/pii-rules"),
    // Synthetic Traffic
    (Method::GET, "/api/admin/synthetic/status"),
    (Method::GET, "/api/admin/synthetic/scenarios"),
    (Method::POST, "/api/admin/synthetic/start"),
    (Method::POST, "/api/admin/synthetic/stop"),
];

#[tokio::test]
async fn test_all_protected_routes_require_auth() {
    let state = create_test_state();
    let app = build_router(state);

    let mut failures = Vec::new();

    for (method, path) in PROTECTED_ROUTES {
        let request = Request::builder()
            .method(method.clone())
            .uri(*path)
            .body(Body::empty())
            .expect("failed to build request");

        let response = app
            .clone()
            .oneshot(request)
            .await
            .expect("failed to execute request");

        let status = response.status();
        if status != StatusCode::UNAUTHORIZED {
            failures.push(format!(
                "{} {} returned {} instead of 401",
                method, path, status
            ));
        }
    }

    if !failures.is_empty() {
        panic!(
            "Auth enforcement failures:\n{}",
            failures.join("\n")
        );
    }
}

#[tokio::test]
async fn test_health_routes_are_public() {
    let state = create_test_state();
    let app = build_router(state);

    // Health routes should be accessible without authentication
    // Note: /ready requires DB connectivity, so we only test /health (liveness)
    let request = Request::builder()
        .method(Method::GET)
        .uri("/health")
        .body(Body::empty())
        .expect("failed to build request");

    let response = app
        .oneshot(request)
        .await
        .expect("failed to execute request");

    assert!(
        response.status().is_success(),
        "/health should be public but returned {}",
        response.status()
    );
}

#[tokio::test]
async fn test_invalid_token_returns_401() {
    let state = create_test_state();
    let app = build_router(state);

    let request = Request::builder()
        .method(Method::GET)
        .uri("/api/admin/keys")
        .header("Authorization", "Bearer invalid-token")
        .body(Body::empty())
        .expect("failed to build request");

    let response = app
        .oneshot(request)
        .await
        .expect("failed to execute request");

    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "Invalid token should return 401"
    );
}

#[tokio::test]
async fn test_malformed_bearer_returns_401() {
    let state = create_test_state();
    let app = build_router(state);

    let request = Request::builder()
        .method(Method::GET)
        .uri("/api/admin/keys")
        .header("Authorization", "Bearer") // Missing token
        .body(Body::empty())
        .expect("failed to build request");

    let response = app
        .oneshot(request)
        .await
        .expect("failed to execute request");

    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "Malformed Bearer should return 401"
    );
}
