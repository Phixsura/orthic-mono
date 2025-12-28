//! Request extractors for authentication.
//!
//! Provides axum extractors for JWT authentication.

use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

use crate::auth::Claims;

/// Error response for authentication failures.
#[derive(Debug, Serialize)]
struct AuthErrorResponse {
    code: String,
    message: String,
}

impl IntoResponse for AuthErrorResponse {
    fn into_response(self) -> Response {
        (StatusCode::UNAUTHORIZED, Json(self)).into_response()
    }
}

/// Authenticated user extracted from JWT.
///
/// This extractor validates the JWT token from the `Authorization` header
/// and extracts the user claims from request extensions.
///
/// **Note**: Requires auth middleware to validate JWT and set Claims in extensions.
///
/// # Example
///
/// ```ignore
/// async fn handler(AuthUser(claims): AuthUser) -> impl IntoResponse {
///     format!("Hello, user {}", claims.sub)
/// }
/// ```
#[derive(Debug, Clone)]
pub struct AuthUser(pub Claims);

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        // Check Authorization header exists
        let _auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AuthErrorResponse {
                    code: "unauthorized".to_string(),
                    message: "Missing Authorization header".to_string(),
                }
                .into_response()
            })?;

        // Get claims from extensions (set by middleware)
        let claims = parts.extensions.get::<Claims>().cloned().ok_or_else(|| {
            AuthErrorResponse {
                code: "unauthorized".to_string(),
                message: "Token validation failed".to_string(),
            }
            .into_response()
        })?;

        Ok(AuthUser(claims))
    }
}

/// Optional authenticated user.
///
/// Similar to `AuthUser` but returns `None` if no valid token is present
/// instead of failing the request.
#[derive(Debug, Clone)]
pub struct OptionalAuthUser(pub Option<Claims>);

impl<S> FromRequestParts<S> for OptionalAuthUser
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(OptionalAuthUser(parts.extensions.get::<Claims>().cloned()))
    }
}

/// Client IP address extractor.
///
/// Extracts client IP from X-Forwarded-For or X-Real-IP headers.
#[derive(Debug, Clone)]
pub struct ClientIp(pub Option<String>);

impl<S> FromRequestParts<S> for ClientIp
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        // Try X-Forwarded-For first
        if let Some(forwarded) = parts.headers.get("x-forwarded-for") {
            if let Ok(value) = forwarded.to_str() {
                if let Some(ip) = value.split(',').next() {
                    return Ok(ClientIp(Some(ip.trim().to_string())));
                }
            }
        }

        // Try X-Real-IP
        if let Some(real_ip) = parts.headers.get("x-real-ip") {
            if let Ok(value) = real_ip.to_str() {
                return Ok(ClientIp(Some(value.to_string())));
            }
        }

        Ok(ClientIp(None))
    }
}

/// User agent extractor.
#[derive(Debug, Clone)]
pub struct UserAgent(pub Option<String>);

impl<S> FromRequestParts<S> for UserAgent
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let ua = parts
            .headers
            .get(axum::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        Ok(UserAgent(ua))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_error_response() {
        let err = AuthErrorResponse {
            code: "test".to_string(),
            message: "Test message".to_string(),
        };
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("test"));
        assert!(json.contains("Test message"));
    }
}
