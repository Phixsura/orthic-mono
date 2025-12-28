//! JWT authentication middleware.
//!
//! Validates JWT tokens issued by orthic-user and injects user context
//! into request extensions for downstream handlers.

use axum::{
    body::Body,
    extract::State,
    http::{header::AUTHORIZATION, Request},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, Algorithm, DecodingKey, TokenData, Validation};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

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

    /// User roles in current organization.
    #[serde(default)]
    pub roles: Vec<String>,

    /// Session ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sid: Option<String>,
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
    pub roles: Vec<String>,
    pub session_id: Option<String>,
}

impl From<Claims> for UserContext {
    fn from(claims: Claims) -> Self {
        Self {
            user_id: claims.sub,
            email: claims.email,
            org_id: claims.org_id,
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
    pub fn from_config(config: &JwtConfig) -> Result<Self, String> {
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
                let public_key =
                    std::fs::read(key_path).map_err(|e| format!("failed to read public key: {}", e))?;
                Self::new_rs256(&public_key, config)
            }
        }
    }

    /// Verify and decode a JWT token.
    pub fn verify(&self, token: &str) -> Result<Claims, JwtError> {
        let token_data: TokenData<Claims> =
            decode(token, &self.decoding_key, &self.validation).map_err(|e| match e.kind() {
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
            JwtError::Expired => ConsoleError::token_expired(),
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
    // For now, we just check if the token's org_id matches (if present)
    // In the future, this could query the organization membership
    if let Some(ref token_org_id) = user_ctx.org_id {
        if token_org_id != &org_id {
            return ConsoleError::forbidden("access denied to this organization").into_response();
        }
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

        let app = Router::new()
            .route("/test", get(protected_handler))
            .layer(middleware::from_fn_with_state(
                validator,
                require_auth_middleware,
            ));

        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
