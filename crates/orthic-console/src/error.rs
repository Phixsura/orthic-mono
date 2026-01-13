//! Error types for orthic-console.
//!
//! Uses OrthicError format: 7-digit codes (MMM_EEEE).
//! Console module range: 500-599
//!
//! - 500_xxxx: General Console errors
//! - 501_xxxx: API Key errors
//! - 502_xxxx: Endpoint errors
//! - 503_xxxx: Provider errors
//! - 504_xxxx: Usage errors
//! - 505_xxxx: Billing errors
//! - 506_xxxx: Webhook errors

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use thiserror::Error;

/// Console error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleErrorCode {
    // 500_xxxx: General Console errors
    InternalError = 500_0001,
    InvalidRequest = 500_0002,
    NotFound = 500_0003,
    Unauthorized = 500_0004,
    Forbidden = 500_0005,
    ValidationFailed = 500_0006,
    DatabaseError = 500_0007,

    // 500_01xx: Authentication errors
    TokenMissing = 500_0101,
    TokenInvalid = 500_0102,
    TokenExpired = 500_0103,
    TokenMalformed = 500_0104,
    SessionInvalid = 500_0105,
    OrgContextMissing = 500_0106,
    WorkspaceContextMissing = 500_0107,

    // 501_xxxx: API Key errors
    ApiKeyNotFound = 501_0001,
    ApiKeyInvalid = 501_0002,
    ApiKeyRevoked = 501_0003,
    ApiKeyExpired = 501_0004,
    ApiKeyLimitExceeded = 501_0005,
    ApiKeyDuplicate = 501_0006,
    ApiKeyRotationFailed = 501_0007,

    // 502_xxxx: Endpoint errors
    EndpointNotFound = 502_0001,
    EndpointInvalid = 502_0002,
    EndpointDisabled = 502_0003,
    EndpointLimitExceeded = 502_0004,
    EndpointProviderMismatch = 502_0005,
    EndpointHasAssociations = 502_0006,

    // 503_xxxx: Provider errors
    ProviderNotFound = 503_0001,
    ProviderInvalid = 503_0002,
    ProviderDisabled = 503_0003,
    ProviderConnectionFailed = 503_0004,
    ProviderApiKeyInvalid = 503_0005,
    ProviderHasEndpoints = 503_0006,
    ProviderNameExists = 503_0007,

    // 504_xxxx: Usage errors
    UsageQueryFailed = 504_0001,
    UsageAggregationFailed = 504_0002,
    UsageExportFailed = 504_0003,
    UsageInvalidDateRange = 504_0004,

    // 505_xxxx: Billing errors
    CreditInsufficient = 505_0001,
    CreditRechareFailed = 505_0002,
    InvoiceNotFound = 505_0003,
    InvoiceGenerationFailed = 505_0004,
    PaymentFailed = 505_0005,

    // 506_xxxx: Webhook errors
    WebhookNotFound = 506_0001,
    WebhookInvalid = 506_0002,
    WebhookDeliveryFailed = 506_0003,
    WebhookUrlInvalid = 506_0004,
    WebhookSecretMissing = 506_0005,
}

impl ConsoleErrorCode {
    /// Get the numeric error code.
    pub fn code(&self) -> i32 {
        *self as i32
    }

    /// Get the HTTP status code for this error.
    pub fn status_code(&self) -> StatusCode {
        match self {
            // 4xx errors
            ConsoleErrorCode::InvalidRequest
            | ConsoleErrorCode::ValidationFailed
            | ConsoleErrorCode::TokenMalformed
            | ConsoleErrorCode::ApiKeyInvalid
            | ConsoleErrorCode::EndpointInvalid
            | ConsoleErrorCode::ProviderInvalid
            | ConsoleErrorCode::WebhookInvalid
            | ConsoleErrorCode::WebhookUrlInvalid
            | ConsoleErrorCode::UsageInvalidDateRange => StatusCode::BAD_REQUEST,

            ConsoleErrorCode::TokenMissing
            | ConsoleErrorCode::TokenInvalid
            | ConsoleErrorCode::TokenExpired
            | ConsoleErrorCode::Unauthorized
            | ConsoleErrorCode::SessionInvalid => StatusCode::UNAUTHORIZED,

            ConsoleErrorCode::Forbidden
            | ConsoleErrorCode::ApiKeyRevoked
            | ConsoleErrorCode::EndpointDisabled
            | ConsoleErrorCode::ProviderDisabled => StatusCode::FORBIDDEN,

            ConsoleErrorCode::NotFound
            | ConsoleErrorCode::ApiKeyNotFound
            | ConsoleErrorCode::EndpointNotFound
            | ConsoleErrorCode::ProviderNotFound
            | ConsoleErrorCode::InvoiceNotFound
            | ConsoleErrorCode::WebhookNotFound => StatusCode::NOT_FOUND,

            ConsoleErrorCode::ApiKeyDuplicate
            | ConsoleErrorCode::EndpointHasAssociations
            | ConsoleErrorCode::ProviderHasEndpoints
            | ConsoleErrorCode::ProviderNameExists => StatusCode::CONFLICT,

            ConsoleErrorCode::ApiKeyLimitExceeded
            | ConsoleErrorCode::EndpointLimitExceeded
            | ConsoleErrorCode::CreditInsufficient => StatusCode::TOO_MANY_REQUESTS,

            ConsoleErrorCode::OrgContextMissing
            | ConsoleErrorCode::WorkspaceContextMissing
            | ConsoleErrorCode::EndpointProviderMismatch
            | ConsoleErrorCode::WebhookSecretMissing => StatusCode::UNPROCESSABLE_ENTITY,

            // 5xx errors
            ConsoleErrorCode::InternalError
            | ConsoleErrorCode::DatabaseError
            | ConsoleErrorCode::ApiKeyRotationFailed
            | ConsoleErrorCode::ProviderConnectionFailed
            | ConsoleErrorCode::ProviderApiKeyInvalid
            | ConsoleErrorCode::UsageQueryFailed
            | ConsoleErrorCode::UsageAggregationFailed
            | ConsoleErrorCode::UsageExportFailed
            | ConsoleErrorCode::CreditRechareFailed
            | ConsoleErrorCode::InvoiceGenerationFailed
            | ConsoleErrorCode::PaymentFailed
            | ConsoleErrorCode::WebhookDeliveryFailed
            | ConsoleErrorCode::ApiKeyExpired => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// Console API error.
#[derive(Debug, Error)]
pub enum ConsoleError {
    #[error("internal error: {message}")]
    Internal {
        code: ConsoleErrorCode,
        message: String,
    },

    #[error("authentication error: {message}")]
    Auth {
        code: ConsoleErrorCode,
        message: String,
    },

    #[error("validation error: {message}")]
    Validation {
        code: ConsoleErrorCode,
        message: String,
        details: Option<Vec<ValidationError>>,
    },

    #[error("not found: {message}")]
    NotFound {
        code: ConsoleErrorCode,
        message: String,
    },

    #[error("forbidden: {message}")]
    Forbidden {
        code: ConsoleErrorCode,
        message: String,
    },

    #[error("conflict: {message}")]
    Conflict {
        code: ConsoleErrorCode,
        message: String,
    },

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Field-level validation error.
#[derive(Debug, Clone, Serialize)]
pub struct ValidationError {
    pub field: String,
    pub message: String,
}

/// Error response body.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Vec<ValidationError>>,
}

impl IntoResponse for ConsoleError {
    fn into_response(self) -> Response {
        let (status, response) = match &self {
            ConsoleError::Internal { code, message } => (
                code.status_code(),
                ErrorResponse {
                    code: code.code(),
                    message: message.clone(),
                    details: None,
                },
            ),
            ConsoleError::Auth { code, message } => (
                code.status_code(),
                ErrorResponse {
                    code: code.code(),
                    message: message.clone(),
                    details: None,
                },
            ),
            ConsoleError::Validation {
                code,
                message,
                details,
            } => (
                code.status_code(),
                ErrorResponse {
                    code: code.code(),
                    message: message.clone(),
                    details: details.clone(),
                },
            ),
            ConsoleError::NotFound { code, message } => (
                code.status_code(),
                ErrorResponse {
                    code: code.code(),
                    message: message.clone(),
                    details: None,
                },
            ),
            ConsoleError::Forbidden { code, message } => (
                code.status_code(),
                ErrorResponse {
                    code: code.code(),
                    message: message.clone(),
                    details: None,
                },
            ),
            ConsoleError::Conflict { code, message } => (
                code.status_code(),
                ErrorResponse {
                    code: code.code(),
                    message: message.clone(),
                    details: None,
                },
            ),
            ConsoleError::Database(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorResponse {
                    code: ConsoleErrorCode::DatabaseError.code(),
                    message: format!("database error: {}", e),
                    details: None,
                },
            ),
        };

        (status, Json(response)).into_response()
    }
}

// Convenience constructors
impl ConsoleError {
    /// Create an internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal {
            code: ConsoleErrorCode::InternalError,
            message: message.into(),
        }
    }

    /// Create an authentication error.
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::Auth {
            code: ConsoleErrorCode::Unauthorized,
            message: message.into(),
        }
    }

    /// Create a token missing error.
    pub fn token_missing() -> Self {
        Self::Auth {
            code: ConsoleErrorCode::TokenMissing,
            message: "Authorization header is required".into(),
        }
    }

    /// Create a token invalid error.
    pub fn token_invalid(message: impl Into<String>) -> Self {
        Self::Auth {
            code: ConsoleErrorCode::TokenInvalid,
            message: message.into(),
        }
    }

    /// Create a token expired error.
    pub fn token_expired() -> Self {
        Self::Auth {
            code: ConsoleErrorCode::TokenExpired,
            message: "Token has expired".into(),
        }
    }

    /// Create a not found error.
    pub fn not_found(resource: &str) -> Self {
        Self::NotFound {
            code: ConsoleErrorCode::NotFound,
            message: format!("{} not found", resource),
        }
    }

    /// Create a validation error.
    pub fn validation(message: impl Into<String>, details: Vec<ValidationError>) -> Self {
        Self::Validation {
            code: ConsoleErrorCode::ValidationFailed,
            message: message.into(),
            details: if details.is_empty() {
                None
            } else {
                Some(details)
            },
        }
    }

    /// Create a forbidden error.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden {
            code: ConsoleErrorCode::Forbidden,
            message: message.into(),
        }
    }

    /// Create an organization context missing error.
    pub fn org_context_missing() -> Self {
        Self::Validation {
            code: ConsoleErrorCode::OrgContextMissing,
            message: "X-Org-Id header is required".into(),
            details: None,
        }
    }

    /// Create a workspace context missing error.
    pub fn workspace_context_missing() -> Self {
        Self::Validation {
            code: ConsoleErrorCode::WorkspaceContextMissing,
            message: "X-Workspace-Id header is required".into(),
            details: None,
        }
    }

    /// Create a database error.
    pub fn database_error(message: impl Into<String>) -> Self {
        Self::Internal {
            code: ConsoleErrorCode::DatabaseError,
            message: message.into(),
        }
    }

    /// Create a validation error with a simple message.
    pub fn validation_error(message: impl Into<String>) -> Self {
        Self::Validation {
            code: ConsoleErrorCode::ValidationFailed,
            message: message.into(),
            details: None,
        }
    }

    /// Create an API key not found error.
    pub fn api_key_not_found(key_id: &str) -> Self {
        Self::NotFound {
            code: ConsoleErrorCode::ApiKeyNotFound,
            message: format!("API key '{}' not found", key_id),
        }
    }

    /// Create an API key revoked error.
    pub fn api_key_revoked(key_id: &str) -> Self {
        Self::Forbidden {
            code: ConsoleErrorCode::ApiKeyRevoked,
            message: format!("API key '{}' has been revoked", key_id),
        }
    }

    /// Create an API key expired error.
    pub fn api_key_expired(key_id: &str) -> Self {
        Self::Forbidden {
            code: ConsoleErrorCode::ApiKeyExpired,
            message: format!("API key '{}' has expired", key_id),
        }
    }

    /// Create an route not found error.
    pub fn route_not_found(route_id: &str) -> Self {
        Self::NotFound {
            code: ConsoleErrorCode::EndpointNotFound,
            message: format!("Endpoint '{}' not found", route_id),
        }
    }

    /// Create a provider not found error.
    pub fn provider_not_found(provider_id: &str) -> Self {
        Self::NotFound {
            code: ConsoleErrorCode::ProviderNotFound,
            message: format!("Provider '{}' not found", provider_id),
        }
    }

    /// Create an route has associations error.
    pub fn route_has_associations(route_id: &str) -> Self {
        Self::Conflict {
            code: ConsoleErrorCode::EndpointHasAssociations,
            message: format!(
                "Endpoint '{}' has associated API keys. Remove associations first.",
                route_id
            ),
        }
    }

    /// Create a provider has routes error.
    pub fn provider_has_routes(provider_id: &str) -> Self {
        Self::Conflict {
            code: ConsoleErrorCode::ProviderHasEndpoints,
            message: format!(
                "Provider '{}' has associated routes. Remove routes first.",
                provider_id
            ),
        }
    }

    /// Create a provider name already exists error.
    pub fn provider_name_exists(name: &str) -> Self {
        Self::Conflict {
            code: ConsoleErrorCode::ProviderNameExists,
            message: format!("Provider with name '{}' already exists in this workspace", name),
        }
    }

    /// Create a provider connection failed error.
    pub fn provider_connection_failed(message: impl Into<String>) -> Self {
        Self::Internal {
            code: ConsoleErrorCode::ProviderConnectionFailed,
            message: message.into(),
        }
    }
}

/// Result type alias for Console operations.
pub type ConsoleResult<T> = Result<T, ConsoleError>;
