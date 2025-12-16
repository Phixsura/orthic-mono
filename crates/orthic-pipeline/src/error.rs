//! Pipeline error types.

use std::fmt;
use thiserror::Error;

/// Error from a pipeline step.
#[derive(Debug, Clone)]
pub struct StepError {
    /// Name of the step that failed.
    pub step: String,
    /// HTTP status code to return.
    pub status: u16,
    /// Error code for API response.
    pub code: String,
    /// Human-readable message.
    pub message: String,
}

impl StepError {
    /// Create a new step error.
    pub fn new(
        step: impl Into<String>,
        status: u16,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            step: step.into(),
            status,
            code: code.into(),
            message: message.into(),
        }
    }

    /// Create a 400 Bad Request error.
    pub fn bad_request(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 400, "bad_request", message)
    }

    /// Create a 401 Unauthorized error.
    pub fn unauthorized(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 401, "unauthorized", message)
    }

    /// Create a 403 Forbidden error.
    pub fn forbidden(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 403, "forbidden", message)
    }

    /// Create a 404 Not Found error.
    pub fn not_found(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 404, "not_found", message)
    }

    /// Create a 429 Rate Limited error.
    pub fn rate_limited(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 429, "rate_limited", message)
    }

    /// Create a 500 Internal Server Error.
    pub fn internal(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 500, "internal_error", message)
    }

    /// Create a 503 Service Unavailable error.
    pub fn unavailable(step: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(step, 503, "service_unavailable", message)
    }
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.step, self.code, self.message)
    }
}

impl std::error::Error for StepError {}

/// Pipeline-level error.
#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("step error: {0}")]
    Step(#[from] StepError),

    #[error("phase error: multiple failures")]
    Phase(Vec<StepError>),
}

impl PipelineError {
    /// Get the first step error.
    pub fn first_error(&self) -> &StepError {
        match self {
            PipelineError::Step(e) => e,
            PipelineError::Phase(errors) => &errors[0],
        }
    }
}
