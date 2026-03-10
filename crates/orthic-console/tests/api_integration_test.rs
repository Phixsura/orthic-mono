//! API integration tests for orthic-console.
//!
//! Tests real HTTP request/response flows through the Axum router,
//! verifying auth middleware, request validation, content-type handling,
//! and route matching.
//!
//! Uses `connect_lazy` for database — handlers that require DB will fail
//! at the query layer, but we test everything up to that point.

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tower::ServiceExt;

use orthic_console::{
    build_router,
    config::{Config, JwtAlgorithm, JwtConfig},
    middleware::{Claims, JwtValidator},
    service::CacheInvalidator,
    AppState,
};

const TEST_SECRET: &str = "test-secret-key-at-least-32-bytes-long";

/// Create a test AppState with minimal configuration.
fn create_test_state() -> Arc<AppState> {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://localhost/orthic_test")
        .expect("failed to create lazy pool");

    let jwt_config = JwtConfig {
        algorithm: JwtAlgorithm::Hs256,
        secret: Some(TEST_SECRET.into()),
        issuer: "orthic-user".into(),
        audience: Some("orthic".into()),
        ..Default::default()
    };
    let jwt_validator =
        JwtValidator::from_config(&jwt_config).expect("failed to create JWT validator");

    let config = Config::default();
    let cache_invalidator = CacheInvalidator::noop();

    Arc::new(AppState::new(
        pool,
        jwt_validator,
        config,
        None,
        cache_invalidator,
    ))
}

/// Create a valid JWT for testing.
fn create_test_token(user_id: &str, workspace_id: Option<&str>) -> String {
    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        iss: "orthic-user".to_string(),
        aud: Some("orthic".to_string()),
        exp: now + 3600, // 1 hour from now
        iat: now,
        nbf: now,
        jti: format!("test-jti-{}", now),
        email: format!("{}@test.com", user_id),
        org_id: Some("org_test_001".to_string()),
        workspace_id: workspace_id.map(String::from),
        roles: vec!["owner".to_string()],
        sid: Some("session_test_001".to_string()),
        claims_version: 1,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(TEST_SECRET.as_bytes()),
    )
    .expect("failed to encode JWT")
}

/// Create a valid JWT with workspace.
fn create_token_with_workspace() -> String {
    create_test_token("user_test_001", Some("ws_test_001"))
}

/// Helper to create an authenticated GET request.
fn auth_get(path: &str, token: &str) -> Request<Body> {
    Request::builder()
        .method(Method::GET)
        .uri(path)
        .header("Authorization", format!("Bearer {}", token))
        .body(Body::empty())
        .expect("failed to build request")
}

/// Helper to create an authenticated POST request with JSON body.
fn auth_post(path: &str, token: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(path)
        .header("Authorization", format!("Bearer {}", token))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_string(body).unwrap()))
        .expect("failed to build request")
}

/// Helper to read response body as JSON.
async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

// ─── Auth middleware integration tests ───

#[tokio::test]
async fn test_valid_token_passes_auth() {
    let state = create_test_state();
    let app = build_router(state);
    let token = create_token_with_workspace();

    // Should pass auth middleware and reach handler (will fail at DB, not at auth)
    let response = app
        .oneshot(auth_get("/api/admin/keys", &token))
        .await
        .unwrap();

    // Should NOT be 401 — token is valid
    assert_ne!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "valid token should pass auth middleware"
    );
}

#[tokio::test]
async fn test_expired_token_returns_401() {
    let state = create_test_state();
    let app = build_router(state);

    // Create an expired token
    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        sub: "user_test".to_string(),
        iss: "orthic-user".to_string(),
        aud: Some("orthic".to_string()),
        exp: now - 3600, // 1 hour ago
        iat: now - 7200,
        nbf: now - 7200,
        jti: "expired-jti".to_string(),
        email: "expired@test.com".to_string(),
        org_id: None,
        workspace_id: None,
        roles: vec![],
        sid: None,
        claims_version: 0,
    };
    let expired_token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(TEST_SECRET.as_bytes()),
    )
    .unwrap();

    let response = app
        .oneshot(auth_get("/api/admin/keys", &expired_token))
        .await
        .unwrap();

    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "expired token should return 401"
    );
}

#[tokio::test]
async fn test_wrong_secret_returns_401() {
    let state = create_test_state();
    let app = build_router(state);

    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        sub: "user_test".to_string(),
        iss: "orthic-user".to_string(),
        aud: Some("orthic".to_string()),
        exp: now + 3600,
        iat: now,
        nbf: now,
        jti: "wrong-jti".to_string(),
        email: "wrong@test.com".to_string(),
        org_id: None,
        workspace_id: None,
        roles: vec![],
        sid: None,
        claims_version: 0,
    };
    let wrong_token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(b"wrong-secret-that-is-32-bytes-x"),
    )
    .unwrap();

    let response = app
        .oneshot(auth_get("/api/admin/keys", &wrong_token))
        .await
        .unwrap();

    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "wrong secret should return 401"
    );
}

// ─── Route matching tests ───

#[tokio::test]
async fn test_unknown_route_returns_404() {
    let state = create_test_state();
    let app = build_router(state);
    let token = create_token_with_workspace();

    let response = app
        .oneshot(auth_get("/api/admin/nonexistent", &token))
        .await
        .unwrap();

    // Should get 404 (or 405 for method mismatch), not 500
    let status = response.status();
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED,
        "unknown route should return 404, got {}",
        status
    );
}

#[tokio::test]
async fn test_wrong_method_returns_405() {
    let state = create_test_state();
    let app = build_router(state);
    let token = create_token_with_workspace();

    // Try DELETE on /api/admin/keys (should be GET or POST)
    let request = Request::builder()
        .method(Method::PUT)
        .uri("/api/admin/keys")
        .header("Authorization", format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    let status = response.status();
    assert!(
        status == StatusCode::METHOD_NOT_ALLOWED || status == StatusCode::NOT_FOUND,
        "wrong method should return 405, got {}",
        status
    );
}

// ─── Request body validation tests ───

#[tokio::test]
async fn test_create_route_requires_json_body() {
    let state = create_test_state();
    let app = build_router(state);
    let token = create_token_with_workspace();

    // POST without Content-Type or body
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/admin/routes")
        .header("Authorization", format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    // Should reject — missing content-type or body
    let status = response.status();
    assert!(
        status.is_client_error(),
        "empty POST to routes should fail with 4xx, got {}",
        status
    );
}

#[tokio::test]
async fn test_create_route_invalid_json_returns_400() {
    let state = create_test_state();
    let app = build_router(state);
    let token = create_token_with_workspace();

    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/admin/routes")
        .header("Authorization", format!("Bearer {}", token))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("not valid json"))
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    let status = response.status();
    assert!(
        status.is_client_error(),
        "invalid JSON should return 4xx, got {}",
        status
    );
}

#[tokio::test]
async fn test_create_api_key_invalid_json_type_returns_4xx() {
    let state = create_test_state();
    let app = build_router(state);
    let token = create_token_with_workspace();

    // POST JSON with wrong type for field (number instead of string)
    let body = serde_json::json!({
        "name": 12345,
        "rpm_limit": "not-a-number"
    });
    let response = app
        .oneshot(auth_post("/api/admin/keys", &token, &body))
        .await
        .unwrap();

    let status = response.status();
    assert!(
        status.is_client_error(),
        "invalid field types should return 4xx, got {}",
        status
    );
}

// ─── API response format tests ───

#[tokio::test]
async fn test_health_returns_json() {
    let state = create_test_state();
    let app = build_router(state);

    let request = Request::builder()
        .method(Method::GET)
        .uri("/health")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    assert!(response.status().is_success());

    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    assert!(
        content_type.contains("application/json"),
        "health should return JSON, got Content-Type: {}",
        content_type
    );

    let body = body_json(response).await;
    assert_eq!(body["status"], "ok", "health body should have status=ok");
}

#[tokio::test]
async fn test_error_response_has_code_and_message() {
    let state = create_test_state();
    let app = build_router(state);

    // No auth token → 401
    let request = Request::builder()
        .method(Method::GET)
        .uri("/api/admin/keys")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let body = body_json(response).await;

    // Error response should have structured format
    assert!(
        body.get("error").is_some() || body.get("message").is_some() || body.get("code").is_some(),
        "error response should have structured error fields, got: {}",
        body
    );
}

// ─── Multiple routes in single test (batch coverage) ───

#[tokio::test]
async fn test_all_crud_endpoints_accept_auth() {
    let state = create_test_state();
    let token = create_token_with_workspace();

    // These endpoints should accept valid auth (not return 401)
    let endpoints = vec![
        (Method::GET, "/api/admin/keys"),
        (Method::GET, "/api/admin/routes"),
        (Method::GET, "/api/admin/providers"),
        (Method::GET, "/api/admin/webhooks"),
        (Method::GET, "/api/admin/chat-logs"),
        (Method::GET, "/api/admin/alerts/rules"),
    ];

    for (method, path) in &endpoints {
        let app = build_router(state.clone());
        let request = Request::builder()
            .method(method.clone())
            .uri(*path)
            .header("Authorization", format!("Bearer {}", token))
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        let status = response.status();

        assert_ne!(
            status,
            StatusCode::UNAUTHORIZED,
            "{} {} should accept valid auth, got {}",
            method,
            path,
            status
        );
    }
}

#[tokio::test]
async fn test_create_endpoints_accept_valid_json() {
    let state = create_test_state();
    let token = create_token_with_workspace();

    // Valid create bodies for each endpoint
    let create_tests: Vec<(&str, Value)> = vec![
        (
            "/api/admin/routes",
            serde_json::json!({
                "name": "test-route",
                "description": "A test route"
            }),
        ),
        (
            "/api/admin/keys",
            serde_json::json!({
                "name": "test-key"
            }),
        ),
        (
            "/api/admin/providers",
            serde_json::json!({
                "name": "test-provider",
                "provider_type": "openai",
                "base_url": "https://api.openai.com/v1",
                "mode": "platform"
            }),
        ),
    ];

    for (path, body) in &create_tests {
        let app = build_router(state.clone());
        let response = app
            .oneshot(auth_post(path, &token, body))
            .await
            .unwrap();

        let status = response.status();
        // Should NOT be 401 (auth passed) or 400/422 (body valid)
        // Will likely be 500 (DB not connected) which is expected
        assert_ne!(
            status,
            StatusCode::UNAUTHORIZED,
            "POST {} should accept auth, got {}",
            path,
            status
        );
        assert_ne!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "POST {} body should be valid, got {}",
            path,
            status
        );
    }
}
