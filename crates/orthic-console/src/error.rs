//! Error types for orthic-console.
//!
//! Uses OrthicError as the underlying error type with axum IntoResponse support.
//!
//! # Usage
//!
//! Common errors have convenience constructors:
//! ```ignore
//! ConsoleError::internal("something failed")
//! ConsoleError::not_found("user")
//! ConsoleError::validation_error("invalid input")
//! ```
//!
//! For other OrthicError variants, use `.into()`:
//! ```ignore
//! OrthicError::api_key_expired(key_id).into()
//! OrthicError::route_has_associations(route_id).into()
//! ```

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
    /// Create from an OrthicError.
    pub fn new(inner: OrthicError) -> Self {
        Self { inner, details: None }
    }

    /// Create with validation field details.
    pub fn with_details(inner: OrthicError, details: Vec<ValidationError>) -> Self {
        Self {
            inner,
            details: if details.is_empty() { None } else { Some(details) },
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
    // High-frequency constructors (keep for ergonomics)
    // ========================================================================

    /// Internal server error (500).
    pub fn internal(message: impl Into<String>) -> Self {
        OrthicError::internal(message).into()
    }

    /// Resource not found (404).
    pub fn not_found(resource: &str) -> Self {
        OrthicError::not_found(format!("{} not found", resource)).into()
    }

    /// Forbidden (403).
    pub fn forbidden(message: impl Into<String>) -> Self {
        OrthicError::forbidden(message).into()
    }

    /// Validation error (400).
    pub fn validation_error(message: impl Into<String>) -> Self {
        OrthicError::validation(message).into()
    }

    /// Validation error with field details (400).
    pub fn validation(message: impl Into<String>, details: Vec<ValidationError>) -> Self {
        Self::with_details(OrthicError::validation(message), details)
    }

    /// Database error (500).
    pub fn database_error(message: impl Into<String>) -> Self {
        OrthicError::database(message).into()
    }

    /// Provider not found (404).
    pub fn provider_not_found(provider_id: &str) -> Self {
        OrthicError::console_provider_not_found(provider_id).into()
    }

    /// Workspace context missing (401).
    pub fn workspace_context_missing() -> Self {
        OrthicError::workspace_context_missing().into()
    }

    /// Organization context missing (401).
    pub fn org_context_missing() -> Self {
        OrthicError::org_context_missing().into()
    }

    /// Token missing (401).
    pub fn token_missing() -> Self {
        OrthicError::token_missing().into()
    }

    /// Token invalid (401).
    pub fn token_invalid(message: impl Into<String>) -> Self {
        OrthicError::token_invalid(message).into()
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
        // SECURITY: Don't expose database error details to clients
        // Log the actual error internally but return generic message
        tracing::error!(error = %err, "Database error occurred");
        Self::new(OrthicError::database("database operation failed"))
    }
}

impl From<orthic_settings::SettingsError> for ConsoleError {
    fn from(err: orthic_settings::SettingsError) -> Self {
        Self::new(OrthicError::from(err))
    }
}

/// Result type alias for Console operations.
pub type ConsoleResult<T> = Result<T, ConsoleError>;
