//! HTTP middleware for authentication and request processing.
//!
//! Provides middleware layers for:
//! - JWT token validation and claims injection
//! - Request tracing and logging with LogId

use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::{header::HeaderValue, header::AUTHORIZATION, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use http_body_util::BodyExt;
use orthic_common::LogId;
use orthic_telemetry::{debug_, info_, info_span_, warn_};
use serde::Serialize;
use std::sync::Arc;
use std::time::Instant;
use tracing::Instrument;

use crate::auth::JwtService;

/// Error response for middleware failures.
#[derive(Debug, Serialize)]
struct MiddlewareError {
    code: String,
    message: String,
}

impl IntoResponse for MiddlewareError {
    fn into_response(self) -> Response {
        let status = match self.code.as_str() {
            "unauthorized" | "token_expired" | "token_invalid" => StatusCode::UNAUTHORIZED,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(self)).into_response()
    }
}

/// JWT authentication middleware.
///
/// Validates the JWT token from the `Authorization: Bearer <token>` header
/// and injects the decoded `Claims` into request extensions.
///
/// # Usage
///
/// ```ignore
/// use axum::{Router, middleware};
/// use orthic_user::http::middleware::auth_middleware;
///
/// let app = Router::new()
///     .route("/protected", get(handler))
///     .layer(middleware::from_fn_with_state(jwt_service, auth_middleware));
/// ```
///
/// # Behavior
///
/// - If no Authorization header is present, the request proceeds without claims
/// - If a valid token is present, Claims are injected into extensions
/// - If an invalid token is present, returns 401 Unauthorized
pub async fn auth_middleware(
    State(jwt_service): State<Arc<JwtService>>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    // Extract Authorization header
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    if let Some(auth_value) = auth_header {
        // Parse "Bearer <token>"
        if let Some(token) = auth_value.strip_prefix("Bearer ") {
            match jwt_service.verify_access_token(token) {
                Ok(claims) => {
                    // Inject claims into request extensions
                    request.extensions_mut().insert(claims);
                }
                Err(err) => {
                    // Token is present but invalid - return error
                    let error = match err {
                        crate::error::AuthError::TokenExpired => MiddlewareError {
                            code: "token_expired".to_string(),
                            message: "Token has expired".to_string(),
                        },
                        crate::error::AuthError::TokenInvalid(msg) => MiddlewareError {
                            code: "token_invalid".to_string(),
                            message: format!("Invalid token: {}", msg),
                        },
                        _ => MiddlewareError {
                            code: "unauthorized".to_string(),
                            message: "Authentication failed".to_string(),
                        },
                    };
                    return error.into_response();
                }
            }
        } else if auth_value.starts_with("Bearer") {
            // Malformed Bearer token (no space after Bearer)
            return MiddlewareError {
                code: "token_invalid".to_string(),
                message: "Malformed Authorization header".to_string(),
            }
            .into_response();
        }
        // Other auth schemes (Basic, etc.) are ignored - no claims injected
    }

    // Continue to next handler
    next.run(request).await
}

/// Require authentication middleware.
///
/// Similar to `auth_middleware` but returns 401 if no valid token is present.
/// Use this for routes that must be authenticated.
///
/// # Usage
///
/// ```ignore
/// use axum::{Router, middleware};
/// use orthic_user::http::middleware::require_auth_middleware;
///
/// let protected_routes = Router::new()
///     .route("/me", get(get_me))
///     .layer(middleware::from_fn_with_state(jwt_service, require_auth_middleware));
/// ```
pub async fn require_auth_middleware(
    State(jwt_service): State<Arc<JwtService>>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    // Extract Authorization header
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    let Some(auth_value) = auth_header else {
        return MiddlewareError {
            code: "unauthorized".to_string(),
            message: "Missing Authorization header".to_string(),
        }
        .into_response();
    };

    // Parse "Bearer <token>"
    let Some(token) = auth_value.strip_prefix("Bearer ") else {
        return MiddlewareError {
            code: "token_invalid".to_string(),
            message: "Invalid Authorization header format. Expected: Bearer <token>".to_string(),
        }
        .into_response();
    };

    // Validate token
    match jwt_service.verify_access_token(token) {
        Ok(claims) => {
            request.extensions_mut().insert(claims);
            next.run(request).await
        }
        Err(err) => {
            let error = match err {
                crate::error::AuthError::TokenExpired => MiddlewareError {
                    code: "token_expired".to_string(),
                    message: "Token has expired".to_string(),
                },
                crate::error::AuthError::TokenInvalid(msg) => MiddlewareError {
                    code: "token_invalid".to_string(),
                    message: format!("Invalid token: {}", msg),
                },
                _ => MiddlewareError {
                    code: "unauthorized".to_string(),
                    message: "Authentication failed".to_string(),
                },
            };
            error.into_response()
        }
    }
}

/// LogId stored in request extensions for downstream handlers.
#[derive(Debug, Clone)]
pub struct RequestLogId(pub LogId);

/// Maximum request/response body size to log (16KB).
const MAX_BODY_LOG_SIZE: usize = 16 * 1024;

/// Sensitive field names that should be masked in logs.
const SENSITIVE_FIELDS: &[&str] = &[
    "password",
    "new_password",
    "old_password",
    "current_password",
    "confirm_password",
    "token",
    "access_token",
    "refresh_token",
    "api_key",
    "secret",
    "authorization",
    "credential",
    "private_key",
];

/// Health check paths that should use DEBUG level logging.
const HEALTH_CHECK_PATHS: &[&str] = &["/health", "/ready", "/livez", "/readyz", "/healthz"];

/// Mask sensitive fields in JSON body.
fn mask_sensitive_fields(body: &str) -> String {
    let mut result = body.to_string();
    for field in SENSITIVE_FIELDS {
        // Match patterns like "password":"value" or "password": "value"
        let patterns = [
            format!(r#""{}":\s*"[^"]*""#, field),
            format!(r#""{}":\s*'[^']*'"#, field),
        ];
        for pattern in patterns {
            if let Ok(re) = regex::Regex::new(&pattern) {
                result = re
                    .replace_all(&result, format!(r#""{}":"***""#, field))
                    .to_string();
            }
        }
    }
    result
}

/// Check if path is a health check endpoint.
fn is_health_check(path: &str) -> bool {
    HEALTH_CHECK_PATHS.iter().any(|p| path == *p)
}

/// Extract client IP from request headers.
fn extract_client_ip(headers: &axum::http::HeaderMap) -> String {
    // Try X-Forwarded-For first (may contain multiple IPs, take the first)
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first_ip) = xff.split(',').next() {
            return first_ip.trim().to_string();
        }
    }
    // Try X-Real-IP
    if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        return xri.to_string();
    }
    // Fallback
    "-".to_string()
}

/// Request logging middleware with LogId generation.
///
/// This middleware:
/// 1. Generates a unique LogId for each request
/// 2. Creates a tracing span with the LogId
/// 3. Logs request start with request body (入参), client IP, content length
/// 4. Logs request completion with response body (出参), duration, and user_id
/// 5. Masks sensitive fields (password, token, api_key, etc.)
/// 6. Uses DEBUG level for health check endpoints
/// 7. Adds X-Log-Id header to response
///
/// # Usage
///
/// ```ignore
/// use axum::{Router, middleware};
/// use orthic_user::http::middleware::request_logging_middleware;
///
/// let app = Router::new()
///     .route("/api", get(handler))
///     .layer(middleware::from_fn(request_logging_middleware));
/// ```
pub async fn request_logging_middleware(request: Request<Body>, next: Next) -> Response {
    let logid = LogId::new();
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let is_health = is_health_check(&path);

    let user_agent = request
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("-")
        .to_string();
    let content_type = request
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let content_length = request
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let client_ip = extract_client_ip(request.headers());

    let span = info_span_!(
        "http_request",
        logid = %logid,
        method = %method,
        path = %path
    );

    let start = Instant::now();

    // Extract and log request body for JSON requests
    let (parts, body) = request.into_parts();
    let body_bytes = to_bytes(body, MAX_BODY_LOG_SIZE * 2)
        .await
        .unwrap_or_default();

    let request_body = if content_type.contains("application/json") && !body_bytes.is_empty() {
        let body_str = String::from_utf8_lossy(&body_bytes);
        let masked = mask_sensitive_fields(&body_str);
        if masked.len() > MAX_BODY_LOG_SIZE {
            format!("{}...(truncated)", &masked[..MAX_BODY_LOG_SIZE])
        } else {
            masked
        }
    } else {
        "-".to_string()
    };

    // Log request start (DEBUG for health checks, INFO for others)
    if is_health {
        debug_!(
            logid = %logid,
            method = %method,
            path = %path,
            client_ip = %client_ip,
            "request started"
        );
    } else {
        info_!(
            logid = %logid,
            method = %method,
            path = %path,
            client_ip = %client_ip,
            content_length = content_length,
            user_agent = %user_agent,
            request_body = %request_body,
            "request started"
        );
    }

    // Reconstruct request with body
    let request = Request::from_parts(parts, Body::from(body_bytes));

    // Execute the request within the span
    let response = next.run(request).instrument(span).await;

    let duration_ms = start.elapsed().as_millis();
    let status = response.status().as_u16();

    // Extract response body for logging
    let (parts, body) = response.into_parts();
    let response_content_type = parts
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let body_bytes = body
        .collect()
        .await
        .map(|b| b.to_bytes())
        .unwrap_or_default();

    let response_body =
        if response_content_type.contains("application/json") && !body_bytes.is_empty() {
            let body_str = String::from_utf8_lossy(&body_bytes);
            let masked = mask_sensitive_fields(&body_str);
            if masked.len() > MAX_BODY_LOG_SIZE {
                format!("{}...(truncated)", &masked[..MAX_BODY_LOG_SIZE])
            } else {
                masked
            }
        } else {
            "-".to_string()
        };

    // Try to extract user_id from response extensions (set by auth middleware)
    // Note: This won't work as extensions are on request, not response
    // We'll log "-" for now; user_id is typically in the span context

    // Log completion (DEBUG for health checks, INFO/WARN for others)
    if is_health {
        debug_!(
            logid = %logid,
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            "request completed"
        );
    } else if status >= 500 {
        warn_!(
            logid = %logid,
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            client_ip = %client_ip,
            response_body = %response_body,
            "request failed"
        );
    } else {
        info_!(
            logid = %logid,
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            client_ip = %client_ip,
            response_body = %response_body,
            "request completed"
        );
    }

    // Reconstruct response with body and add X-Log-Id header
    let mut response = Response::from_parts(parts, Body::from(body_bytes));
    if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
        response.headers_mut().insert("X-Log-Id", v);
    }

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
        middleware,
        routing::get,
        Router,
    };
    use tower::ServiceExt;

    use crate::auth::{JwtConfig, JwtService};

    fn test_jwt_service() -> Arc<JwtService> {
        Arc::new(JwtService::new_hs256(
            b"test-secret-key-at-least-32-bytes",
            JwtConfig::default(),
        ))
    }

    async fn protected_handler() -> &'static str {
        "protected"
    }

    #[tokio::test]
    async fn test_auth_middleware_no_header() {
        let jwt_service = test_jwt_service();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(jwt_service, auth_middleware));

        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        // Should succeed (no auth required for this middleware)
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_auth_middleware_valid_token() {
        let jwt_service = test_jwt_service();

        let token_pair = jwt_service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                None,
                None,
                vec![],
                "sess_456",
            )
            .unwrap();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(jwt_service, auth_middleware));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header(
                        AUTHORIZATION,
                        format!("Bearer {}", token_pair.access_token.token),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_auth_middleware_invalid_token() {
        let jwt_service = test_jwt_service();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(jwt_service, auth_middleware));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header(AUTHORIZATION, "Bearer invalid-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_require_auth_middleware_no_header() {
        let jwt_service = test_jwt_service();

        let app = Router::new().route("/test", get(protected_handler)).layer(
            middleware::from_fn_with_state(jwt_service, require_auth_middleware),
        );

        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        // Should fail without auth
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_require_auth_middleware_valid_token() {
        let jwt_service = test_jwt_service();

        let token_pair = jwt_service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                None,
                None,
                vec![],
                "sess_456",
            )
            .unwrap();

        let app = Router::new().route("/test", get(protected_handler)).layer(
            middleware::from_fn_with_state(jwt_service, require_auth_middleware),
        );

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header(
                        AUTHORIZATION,
                        format!("Bearer {}", token_pair.access_token.token),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_malformed_bearer_header() {
        let jwt_service = test_jwt_service();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(jwt_service, auth_middleware));

        // "Bearer" without space and token
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header(AUTHORIZATION, "Bearertoken")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
