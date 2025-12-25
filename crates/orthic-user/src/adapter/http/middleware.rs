//! HTTP middleware for authentication and request processing.
//!
//! Provides middleware layers for:
//! - JWT token validation and claims injection
//! - Request tracing and logging

use axum::{
    body::Body,
    extract::State,
    http::{header::AUTHORIZATION, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use std::sync::Arc;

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
            .layer(middleware::from_fn_with_state(
                jwt_service,
                auth_middleware,
            ));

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
            .generate_token_pair("usr_123", "test@example.com", None, vec![], "sess_456")
            .unwrap();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(
                jwt_service,
                auth_middleware,
            ));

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
            .layer(middleware::from_fn_with_state(
                jwt_service,
                auth_middleware,
            ));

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

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(
                jwt_service,
                require_auth_middleware,
            ));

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
            .generate_token_pair("usr_123", "test@example.com", None, vec![], "sess_456")
            .unwrap();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(
                jwt_service,
                require_auth_middleware,
            ));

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
            .layer(middleware::from_fn_with_state(
                jwt_service,
                auth_middleware,
            ));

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
