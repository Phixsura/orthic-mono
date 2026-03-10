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
            PipelineError::Phase(errors) => errors
                .first()
                .expect("Phase errors should never be empty"),
        }
    }
}

impl From<OrthicError> for PipelineError {
    fn from(e: OrthicError) -> Self {
        PipelineError::Step(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orthic_common::ErrorCode;

    #[test]
    fn test_pipeline_error_step_display() {
        let err = PipelineError::Step(OrthicError::internal("handler failed"));
        let display = format!("{}", err);
        assert!(display.contains("step error:"));
        assert!(display.contains("handler failed"));
    }

    #[test]
    fn test_pipeline_error_phase_display() {
        let errors = vec![
            OrthicError::internal("error 1"),
            OrthicError::unauthorized("error 2"),
        ];
        let err = PipelineError::Phase(errors);
        let display = format!("{}", err);
        assert!(display.contains("phase errors:"));
        assert!(display.contains("error 1"));
        assert!(display.contains("error 2"));
    }

    #[test]
    fn test_pipeline_error_first_error_step() {
        let err = PipelineError::Step(OrthicError::new(ErrorCode::RATE_LIMITED, "rate limited"));
        let first = err.first_error();
        assert_eq!(first.code, ErrorCode::RATE_LIMITED);
        assert_eq!(first.message, "rate limited");
    }

    #[test]
    fn test_pipeline_error_first_error_phase() {
        let errors = vec![
            OrthicError::new(ErrorCode::UNAUTHORIZED, "auth failed"),
            OrthicError::new(ErrorCode::RATE_LIMITED, "rate limited"),
        ];
        let err = PipelineError::Phase(errors);
        let first = err.first_error();
        assert_eq!(first.code, ErrorCode::UNAUTHORIZED);
        assert_eq!(first.message, "auth failed");
    }

    #[test]
    fn test_pipeline_error_from_orthic_error() {
        let orthic_err = OrthicError::internal("something broke");
        let pipeline_err: PipelineError = orthic_err.into();
        match pipeline_err {
            PipelineError::Step(e) => {
                assert_eq!(e.code, ErrorCode::INTERNAL);
                assert_eq!(e.message, "something broke");
            }
            _ => panic!("expected Step variant"),
        }
    }

    #[test]
    fn test_pipeline_error_is_std_error() {
        let err = PipelineError::Step(OrthicError::internal("test"));
        // Verify it implements std::error::Error
        let _: &dyn std::error::Error = &err;
    }

    #[test]
    fn test_pipeline_error_phase_single_error() {
        let errors = vec![OrthicError::not_found("missing")];
        let err = PipelineError::Phase(errors);
        let display = format!("{}", err);
        assert!(display.contains("phase errors:"));
        assert!(display.contains("missing"));
        // No comma for single error
        assert!(!display.contains(", "));
    }

    #[test]
    fn test_pipeline_error_phase_multiple_errors() {
        let errors = vec![
            OrthicError::internal("err1"),
            OrthicError::internal("err2"),
            OrthicError::internal("err3"),
        ];
        let err = PipelineError::Phase(errors);
        let first = err.first_error();
        assert_eq!(first.message, "err1");
    }
}
