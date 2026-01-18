//! Error types for orthic-console.
//!
//! Uses OrthicError as the underlying error type with axum IntoResponse support.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use orthic_common::OrthicError;
use serde::Serialize;

/// Field-level validation error.
#[derive(Debug, Clone, Serialize)]
pub struct ValidationError {
    pub field: String,
    pub message: String,
}

/// Console API error (wrapper around OrthicError for axum compatibility).
#[derive(Debug)]
pub struct ConsoleError {
    inner: OrthicError,
    details: Option<Vec<ValidationError>>,
}

impl ConsoleError {
    /// Create a new console error.
    pub fn new(inner: OrthicError) -> Self {
        Self {
            inner,
            details: None,
        }
    }

    /// Create a new console error with validation details.
    pub fn with_details(inner: OrthicError, details: Vec<ValidationError>) -> Self {
        Self {
            inner,
            details: if details.is_empty() {
                None
            } else {
                Some(details)
            },
        }
    }

    /// Get the underlying OrthicError.
    pub fn inner(&self) -> &OrthicError {
        &self.inner
    }

    /// Get HTTP status code.
    pub fn status(&self) -> StatusCode {
        self.inner.status()
    }

    // ========================================================================
    // Convenience constructors (delegate to OrthicError)
    // ========================================================================

    /// Create an internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(OrthicError::internal(message))
    }

    /// Create an unauthorized error.
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(OrthicError::unauthorized(message))
    }

    /// Create a not found error.
    pub fn not_found(resource: &str) -> Self {
        Self::new(OrthicError::not_found(format!("{} not found", resource)))
    }

    /// Create a forbidden error.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(OrthicError::forbidden(message))
    }

    /// Create a validation error with field-level details.
    pub fn validation(message: impl Into<String>, details: Vec<ValidationError>) -> Self {
        Self::with_details(OrthicError::validation(message), details)
    }

    /// Create a simple validation error.
    pub fn validation_error(message: impl Into<String>) -> Self {
        Self::new(OrthicError::validation(message))
    }

    /// Create a database error.
    pub fn database_error(message: impl Into<String>) -> Self {
        Self::new(OrthicError::database(message))
    }

    /// Create a token missing error.
    pub fn token_missing() -> Self {
        Self::new(OrthicError::token_missing())
    }

    /// Create a token invalid error.
    pub fn token_invalid(message: impl Into<String>) -> Self {
        Self::new(OrthicError::token_invalid(message))
    }

    /// Create a token expired error.
    pub fn token_expired() -> Self {
        Self::new(OrthicError::token_expired())
    }

    /// Create an organization context missing error.
    pub fn org_context_missing() -> Self {
        Self::new(OrthicError::org_context_missing())
    }

    /// Create a workspace context missing error.
    pub fn workspace_context_missing() -> Self {
        Self::new(OrthicError::workspace_context_missing())
    }

    /// Create an API key not found error.
    pub fn api_key_not_found(key_id: &str) -> Self {
        Self::new(OrthicError::api_key_not_found(key_id))
    }

    /// Create an API key revoked error.
    pub fn api_key_revoked(key_id: &str) -> Self {
        Self::new(OrthicError::api_key_revoked(key_id))
    }

    /// Create an API key expired error.
    pub fn api_key_expired(key_id: &str) -> Self {
        Self::new(OrthicError::api_key_expired(key_id))
    }

    /// Create a route not found error.
    pub fn route_not_found(route_id: &str) -> Self {
        Self::new(OrthicError::route_not_found(route_id))
    }

    /// Create a provider not found error.
    pub fn provider_not_found(provider_id: &str) -> Self {
        Self::new(OrthicError::console_provider_not_found(provider_id))
    }

    /// Create a route has associations error.
    pub fn route_has_associations(route_id: &str) -> Self {
        Self::new(OrthicError::route_has_associations(route_id))
    }

    /// Create a provider has routes error.
    pub fn provider_has_routes(provider_id: &str) -> Self {
        Self::new(OrthicError::provider_has_routes(provider_id))
    }

    /// Create a provider name exists error.
    pub fn provider_name_exists(name: &str) -> Self {
        Self::new(OrthicError::provider_name_exists(name))
    }

    /// Create a provider connection failed error.
    pub fn provider_connection_failed(message: impl Into<String>) -> Self {
        Self::new(OrthicError::provider_connection_failed(message))
    }
}

/// Error response body.
#[derive(Debug, Serialize)]
struct ErrorResponse {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Vec<ValidationError>>,
}

impl IntoResponse for ConsoleError {
    fn into_response(self) -> Response {
        let status = self.inner.status();
        let response = ErrorResponse {
            code: self.inner.error_code(),
            message: self.inner.message,
            details: self.details,
        };
        (status, Json(response)).into_response()
    }
}

impl std::fmt::Display for ConsoleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.inner)
    }
}

impl std::error::Error for ConsoleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.inner.source()
    }
}

impl From<OrthicError> for ConsoleError {
    fn from(err: OrthicError) -> Self {
        Self::new(err)
    }
}

impl From<sqlx::Error> for ConsoleError {
    fn from(err: sqlx::Error) -> Self {
        Self::new(OrthicError::database(err.to_string()))
    }
}

impl From<orthic_settings::SettingsError> for ConsoleError {
    fn from(err: orthic_settings::SettingsError) -> Self {
        Self::new(OrthicError::from(err))
    }
}

/// Result type alias for Console operations.
pub type ConsoleResult<T> = Result<T, ConsoleError>;
