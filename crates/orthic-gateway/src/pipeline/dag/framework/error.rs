//! Pipeline error types.
//!
//! Uses OrthicError as the unified error type for all pipeline operations.

use orthic_common::OrthicError;

/// Pipeline-level error.
#[derive(Debug)]
pub enum PipelineError {
    /// A step failed.
    Step(OrthicError),
    /// Multiple steps failed (in parallel execution).
    Phase(Vec<OrthicError>),
}

impl std::fmt::Display for PipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PipelineError::Step(e) => write!(f, "step error: {}", e),
            PipelineError::Phase(errors) => {
                write!(f, "phase errors: ")?;
                for (i, e) in errors.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", e)?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for PipelineError {}

impl PipelineError {
    /// Get the first error.
    pub fn first_error(&self) -> &OrthicError {
        match self {
            PipelineError::Step(e) => e,
            PipelineError::Phase(errors) => &errors[0],
        }
    }
}

impl From<OrthicError> for PipelineError {
    fn from(e: OrthicError) -> Self {
        PipelineError::Step(e)
    }
}
