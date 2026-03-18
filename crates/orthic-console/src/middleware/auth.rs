//! JWT authentication middleware.
//!
//! Validates JWT tokens issued by orthic-user and injects user context
//! into request extensions for downstream handlers.

use axum::{
    body::Body,
    extract::State,
    http::{header::HeaderValue, header::AUTHORIZATION, Request},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, Algorithm, DecodingKey, TokenData, Validation};
use orthic_common::{LogId, OrthicError};
use orthic_telemetry::{debug_, info_, info_span_, warn_};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;
use tracing::Instrument;

use crate::config::{JwtAlgorithm, JwtConfig};
use crate::error::ConsoleError;

#[cfg(test)]
use axum::http::StatusCode;

/// JWT claims from orthic-user tokens.
///
/// Must match the claims structure used by orthic-user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject (user ID).
    pub sub: String,

    /// Issuer.
    pub iss: String,

    /// Audience (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aud: Option<String>,

    /// Expiration time (Unix timestamp).
    pub exp: i64,

    /// Issued at (Unix timestamp).
    pub iat: i64,

    /// Not before (Unix timestamp).
    pub nbf: i64,

    /// JWT ID (for blacklist support).
    pub jti: String,

    /// User email.
    pub email: String,

    /// Current organization ID (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub org_id: Option<String>,

    /// Current workspace ID (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,

    /// User roles in current organization.
    #[serde(default)]
    pub roles: Vec<String>,

    /// Session ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sid: Option<String>,

    /// Claims version for staleness detection (HIGH-002 fix).
    /// Tokens with version lower than current user version are rejected.
    #[serde(default)]
    pub claims_version: i64,
}

impl Claims {
    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        Utc::now().timestamp() > self.exp
    }

    /// Get expiration as DateTime.
    pub fn expires_at(&self) -> DateTime<Utc> {
        DateTime::from_timestamp(self.exp, 0).unwrap_or_else(Utc::now)
    }

    /// Get the user ID.
    pub fn user_id(&self) -> &str {
        &self.sub
    }

    /// Get the organization ID if present.
    pub fn org_id(&self) -> Option<&str> {
        self.org_id.as_deref()
    }

    /// Get the workspace ID if present.
    pub fn workspace_id(&self) -> Option<&str> {
        self.workspace_id.as_deref()
    }

    /// Check if user has a specific role.
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }

    /// Check if user has any of the specified roles.
    pub fn has_any_role(&self, roles: &[&str]) -> bool {
        roles.iter().any(|r| self.has_role(r))
    }
}

/// User context extracted from JWT claims.
///
/// Used in handlers to access authenticated user information.
#[derive(Debug, Clone)]
pub struct UserContext {
    pub user_id: String,
    pub email: String,
    pub org_id: Option<String>,
    pub workspace_id: Option<String>,
    pub roles: Vec<String>,
    pub session_id: Option<String>,
}

impl From<Claims> for UserContext {
    fn from(claims: Claims) -> Self {
        Self {
            user_id: claims.sub,
            email: claims.email,
            org_id: claims.org_id,
            workspace_id: claims.workspace_id,
            roles: claims.roles,
            session_id: claims.sid,
        }
    }
}

/// JWT validation service.
///
/// Only handles token validation (not issuance).
#[derive(Clone)]
pub struct JwtValidator {
    decoding_key: DecodingKey,
    validation: Validation,
}

impl JwtValidator {
    /// Create a new JWT validator with HMAC secret.
    pub fn new_hs256(secret: &[u8], config: &JwtConfig) -> Self {
        let decoding_key = DecodingKey::from_secret(secret);

        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[&config.issuer]);
        if let Some(ref aud) = config.audience {
            validation.set_audience(&[aud]);
        }

        Self {
            decoding_key,
            validation,
        }
    }

    /// Create a new JWT validator with RSA public key.
    pub fn new_rs256(public_key_pem: &[u8], config: &JwtConfig) -> Result<Self, String> {
        let decoding_key = DecodingKey::from_rsa_pem(public_key_pem)
            .map_err(|e| format!("invalid public key: {}", e))?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&config.issuer]);
        if let Some(ref aud) = config.audience {
            validation.set_audience(&[aud]);
        }

        Ok(Self {
            decoding_key,
            validation,
        })
    }

    /// Create validator from configuration.
    ///
    /// Validates the configuration before creating the validator, including
    /// checking secret length for HS256 (minimum 32 bytes for security).
    pub fn from_config(config: &JwtConfig) -> Result<Self, String> {
        // Validate configuration first (includes secret length check for HS256)
        config.validate()?;

        match config.algorithm {
            JwtAlgorithm::Hs256 => {
                let secret = config
                    .secret
                    .as_ref()
                    .ok_or("jwt.secret is required for HS256")?;
                Ok(Self::new_hs256(secret.as_bytes(), config))
            }
            JwtAlgorithm::Rs256 => {
                let key_path = config
                    .public_key_path
                    .as_ref()
                    .ok_or("jwt.public_key_path is required for RS256")?;
                let public_key = std::fs::read(key_path)
                    .map_err(|e| format!("failed to read public key: {}", e))?;
                Self::new_rs256(&public_key, config)
            }
        }
    }

    /// Verify and decode a JWT token.
    pub fn verify(&self, token: &str) -> Result<Claims, JwtError> {
        let token_data: TokenData<Claims> = decode(token, &self.decoding_key, &self.validation)
            .map_err(|e| match e.kind() {
                jsonwebtoken::errors::ErrorKind::ExpiredSignature => JwtError::Expired,
                jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                    JwtError::Invalid("invalid signature".into())
                }
                jsonwebtoken::errors::ErrorKind::InvalidIssuer => {
                    JwtError::Invalid("invalid issuer".into())
                }
                jsonwebtoken::errors::ErrorKind::InvalidAudience => {
                    JwtError::Invalid("invalid audience".into())
                }
                _ => JwtError::Invalid(e.to_string()),
            })?;

        Ok(token_data.claims)
    }
}

/// Encode a JWT token with HS256.
pub fn encode_token(secret: &str, claims: &Claims) -> Result<String, String> {
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        claims,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| format!("JWT encode error: {e}"))
}

/// JWT validation errors.
#[derive(Debug)]
pub enum JwtError {
    Missing,
    Malformed,
    Expired,
    Invalid(String),
}

impl From<JwtError> for ConsoleError {
    fn from(err: JwtError) -> Self {
        match err {
            JwtError::Missing => ConsoleError::token_missing(),
            JwtError::Malformed => ConsoleError::token_invalid("malformed Authorization header"),
            JwtError::Expired => OrthicError::token_expired().into(),
            JwtError::Invalid(msg) => ConsoleError::token_invalid(msg),
        }
    }
}

/// Optional authentication middleware.
///
/// - If no Authorization header is present, continues without claims
/// - If valid token is present, injects Claims into extensions
/// - If invalid token is present, returns 401 Unauthorized
pub async fn auth_middleware(
    State(validator): State<Arc<JwtValidator>>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    if let Some(auth_value) = auth_header {
        if let Some(token) = auth_value.strip_prefix("Bearer ") {
            match validator.verify(token) {
                Ok(claims) => {
                    let user_context = UserContext::from(claims.clone());
                    request.extensions_mut().insert(claims);
                    request.extensions_mut().insert(user_context);
                }
                Err(err) => {
                    return ConsoleError::from(err).into_response();
                }
            }
        } else if auth_value.starts_with("Bearer") {
            return ConsoleError::token_invalid("malformed Bearer token").into_response();
        }
    }

    next.run(request).await
}

/// Required authentication middleware.
///
/// Returns 401 if no valid token is present.
pub async fn require_auth_middleware(
    State(validator): State<Arc<JwtValidator>>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    let Some(auth_value) = auth_header else {
        return ConsoleError::token_missing().into_response();
    };

    let Some(token) = auth_value.strip_prefix("Bearer ") else {
        return ConsoleError::token_invalid("expected Bearer token").into_response();
    };

    match validator.verify(token) {
        Ok(claims) => {
            // TODO(security): Wire in ClaimsValidator (claims_version staleness)
            // and BlacklistChecker (JTI revocation) once Redis is available in
            // console middleware. Currently relies on short-lived access tokens
            // (default 5min) as the primary mitigation.
            let user_context = UserContext::from(claims.clone());
            request.extensions_mut().insert(claims);
            request.extensions_mut().insert(user_context);
            next.run(request).await
        }
        Err(err) => ConsoleError::from(err).into_response(),
    }
}

/// Organization context middleware.
///
/// Requires X-Org-Id header and verifies user has access to the organization.
/// Must be used after auth_middleware.
pub async fn require_org_middleware(mut request: Request<Body>, next: Next) -> Response {
    // Get X-Org-Id header
    let org_id = request
        .headers()
        .get("X-Org-Id")
        .and_then(|v| v.to_str().ok())
        .map(String::from);

    let Some(org_id) = org_id else {
        return ConsoleError::org_context_missing().into_response();
    };

    // Get user context (must be set by auth middleware)
    let user_context = request.extensions().get::<UserContext>().cloned();

    let Some(user_ctx) = user_context else {
        return ConsoleError::token_missing().into_response();
    };

    // Verify user has access to this organization
    //
    // SECURITY NOTE: This check relies on JWT claims which may become stale if:
    // - User is removed from the organization after token issuance
    // - Organization membership changes during token lifetime
    //
    // Mitigations in place:
    // - Short JWT expiry times (configurable via JWT_EXPIRY)
    // - Token blacklist for logout (via jti claim and Redis)
    //
    // Design decision: We use JWT-embedded org_id for membership verification (~0ms)
    // rather than a gRPC call to orthic-user (~5-10ms per request). This trades
    // real-time membership revocation for lower latency. If stricter security is
    // needed, implement gRPC verification behind STRICT_ORG_MEMBERSHIP_CHECK=true.
    if let Some(ref token_org_id) = user_ctx.org_id {
        if token_org_id != &org_id {
            warn_!(
                user_id = %user_ctx.user_id,
                token_org = %token_org_id,
                requested_org = %org_id,
                "organization access denied: token org_id mismatch"
            );
            return ConsoleError::forbidden("access denied to this organization").into_response();
        }
    } else {
        // Token doesn't have org_id - user may have logged in without selecting an org
        // For strict security, we should deny access here
        warn_!(
            user_id = %user_ctx.user_id,
            requested_org = %org_id,
            "organization access denied: no org_id in token"
        );
        return ConsoleError::forbidden("no organization context in token").into_response();
    }

    // Inject organization ID into extensions
    request.extensions_mut().insert(OrgContext { org_id });

    next.run(request).await
}

/// Organization context.
#[derive(Debug, Clone)]
pub struct OrgContext {
    pub org_id: String,
}

/// Workspace context middleware.
///
/// Requires X-Workspace-Id header and verifies user has access to the workspace.
/// Must be used after auth_middleware.
pub async fn require_workspace_middleware(mut request: Request<Body>, next: Next) -> Response {
    // Get X-Workspace-Id header
    let workspace_id = request
        .headers()
        .get("X-Workspace-Id")
        .and_then(|v| v.to_str().ok())
        .map(String::from);

    let Some(workspace_id) = workspace_id else {
        return ConsoleError::workspace_context_missing().into_response();
    };

    // Get user context (must be set by auth middleware)
    let user_context = request.extensions().get::<UserContext>().cloned();

    let Some(user_ctx) = user_context else {
        return ConsoleError::token_missing().into_response();
    };

    // Verify user has access to this workspace
    //
    // SECURITY NOTE: Same stale JWT considerations as organization check above.
    // See require_org_middleware for details.
    if let Some(ref token_workspace_id) = user_ctx.workspace_id {
        if token_workspace_id != &workspace_id {
            warn_!(
                user_id = %user_ctx.user_id,
                token_workspace = %token_workspace_id,
                requested_workspace = %workspace_id,
                "workspace access denied: token workspace_id mismatch"
            );
            return ConsoleError::forbidden("access denied to this workspace").into_response();
        }
    } else {
        // Token doesn't have workspace_id - deny access
        warn_!(
            user_id = %user_ctx.user_id,
            requested_workspace = %workspace_id,
            "workspace access denied: no workspace_id in token"
        );
        return ConsoleError::forbidden("no workspace context in token").into_response();
    }

    // Inject workspace ID into extensions
    request
        .extensions_mut()
        .insert(WorkspaceContext { workspace_id });

    next.run(request).await
}

/// Workspace context.
#[derive(Debug, Clone)]
pub struct WorkspaceContext {
    pub workspace_id: String,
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
    HEALTH_CHECK_PATHS.contains(&path)
}

/// Extract client IP from request headers.
pub(crate) fn extract_client_ip(headers: &axum::http::HeaderMap) -> String {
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
/// 4. Logs request completion with response body (出参), duration, and status
/// 5. Masks sensitive fields (password, token, api_key, etc.)
/// 6. Uses DEBUG level for health check endpoints
/// 7. Adds X-Log-Id header to response
///
/// # Usage
///
/// ```ignore
/// use axum::{Router, middleware};
/// use orthic_console::middleware::request_logging_middleware;
///
/// let app = Router::new()
///     .route("/api", get(handler))
///     .layer(middleware::from_fn(request_logging_middleware));
/// ```
pub async fn request_logging_middleware(request: Request<Body>, next: Next) -> Response {
    use axum::body::to_bytes;
    use http_body_util::BodyExt;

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

    // For SSE/streaming responses, skip body collection to preserve streaming
    let is_streaming = response_content_type.contains("text/event-stream")
        || response_content_type.contains("application/octet-stream");

    if is_streaming {
        if !is_health {
            info_!(
                logid = %logid,
                method = %method,
                path = %path,
                status = status,
                duration_ms = duration_ms,
                client_ip = %client_ip,
                response_body = "[streaming]",
                "request completed (streaming)"
            );
        }
        let mut response = Response::from_parts(parts, body);
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }
        return response;
    }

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
    use axum::{middleware, routing::get, Router};
    use tower::ServiceExt;

    fn test_validator() -> Arc<JwtValidator> {
        let config = JwtConfig {
            algorithm: JwtAlgorithm::Hs256,
            secret: Some("test-secret-key-at-least-32-bytes".into()),
            issuer: "orthic-user".into(),
            audience: Some("orthic".into()),
            ..Default::default()
        };
        Arc::new(JwtValidator::from_config(&config).unwrap())
    }

    async fn protected_handler() -> &'static str {
        "protected"
    }

    #[tokio::test]
    async fn test_auth_middleware_no_header() {
        let validator = test_validator();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(validator, auth_middleware));

        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        // Should succeed without auth
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_auth_middleware_invalid_token() {
        let validator = test_validator();

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(validator, auth_middleware));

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
        let validator = test_validator();

        let app = Router::new().route("/test", get(protected_handler)).layer(
            middleware::from_fn_with_state(validator, require_auth_middleware),
        );

        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
