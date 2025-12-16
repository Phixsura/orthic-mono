//! The main Pipeline structure.

use crate::{Phase, StepError};
use tracing::{debug, warn};

/// Pipeline-level error type.
#[derive(Debug)]
pub enum PipelineError {
    /// A step failed.
    Step(StepError),
    /// Multiple steps failed (in parallel execution).
    Phase(Vec<StepError>),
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
    /// Get the first step error.
    pub fn first_error(&self) -> &StepError {
        match self {
            PipelineError::Step(e) => e,
            PipelineError::Phase(errors) => &errors[0],
        }
    }
}

/// The main pipeline that orchestrates phases and steps.
///
/// A pipeline consists of three main phase groups:
/// - `pre_request`: Executed before forwarding (auth, rate limit, filter)
/// - `pre_forward`: Executed before actual forwarding (quota, credit check)
/// - `post_response`: Executed after response (billing, usage, audit)
pub struct Pipeline<Ctx> {
    /// Pre-request phases (auth, rate limit, filter).
    pre_request: Vec<Phase<Ctx>>,
    /// Pre-forward phases (quota, credit check).
    pre_forward: Vec<Phase<Ctx>>,
    /// Post-response phases (billing, usage, audit).
    post_response: Vec<Phase<Ctx>>,
}

impl<Ctx: Send> Pipeline<Ctx> {
    /// Create a new empty pipeline.
    pub fn new() -> Self {
        Self {
            pre_request: Vec::new(),
            pre_forward: Vec::new(),
            post_response: Vec::new(),
        }
    }

    /// Create a pipeline builder.
    pub fn builder() -> PipelineBuilder<Ctx> {
        PipelineBuilder::new()
    }

    /// Execute pre-request phases.
    ///
    /// This includes authentication, rate limiting, and content filtering.
    pub async fn execute_pre_request(&self, ctx: &mut Ctx) -> Result<(), PipelineError> {
        debug!("executing pre_request phases");

        for phase in &self.pre_request {
            phase
                .execute(ctx)
                .await
                .map_err(|errors| PipelineError::Step(errors.into_iter().next().unwrap()))?;
        }

        Ok(())
    }

    /// Execute pre-forward phases.
    ///
    /// This includes quota and credit checks.
    pub async fn execute_pre_forward(&self, ctx: &mut Ctx) -> Result<(), PipelineError> {
        debug!("executing pre_forward phases");

        for phase in &self.pre_forward {
            phase
                .execute(ctx)
                .await
                .map_err(|errors| PipelineError::Step(errors.into_iter().next().unwrap()))?;
        }

        Ok(())
    }

    /// Execute post-response phases.
    ///
    /// This includes billing, usage recording, and audit logging.
    /// Errors in post-response are logged but don't fail the request.
    pub async fn execute_post_response(&self, ctx: &mut Ctx) {
        debug!("executing post_response phases");

        for phase in &self.post_response {
            if let Err(errors) = phase.execute(ctx).await {
                for e in errors {
                    warn!(
                        phase = phase.name(),
                        error = %e,
                        "post_response phase error (non-fatal)"
                    );
                }
            }
        }
    }

    /// Notify all phases of success.
    pub async fn notify_success(&self, ctx: &Ctx) {
        for phase in &self.pre_request {
            phase.notify_success(ctx).await;
        }
        for phase in &self.pre_forward {
            phase.notify_success(ctx).await;
        }
        for phase in &self.post_response {
            phase.notify_success(ctx).await;
        }
    }

    /// Notify all phases of error and perform rollback.
    pub async fn notify_error(&self, ctx: &Ctx, error: &StepError) {
        for phase in &self.pre_request {
            phase.notify_error(ctx, error).await;
        }
        for phase in &self.pre_forward {
            phase.notify_error(ctx, error).await;
        }
    }
}

impl<Ctx: Send> Default for Pipeline<Ctx> {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for constructing pipelines.
pub struct PipelineBuilder<Ctx> {
    pre_request: Vec<Phase<Ctx>>,
    pre_forward: Vec<Phase<Ctx>>,
    post_response: Vec<Phase<Ctx>>,
}

impl<Ctx: Send> PipelineBuilder<Ctx> {
    /// Create a new pipeline builder.
    pub fn new() -> Self {
        Self {
            pre_request: Vec::new(),
            pre_forward: Vec::new(),
            post_response: Vec::new(),
        }
    }

    /// Add a pre-request phase.
    pub fn pre_request(mut self, phase: Phase<Ctx>) -> Self {
        self.pre_request.push(phase);
        self
    }

    /// Add a pre-forward phase.
    pub fn pre_forward(mut self, phase: Phase<Ctx>) -> Self {
        self.pre_forward.push(phase);
        self
    }

    /// Add a post-response phase.
    pub fn post_response(mut self, phase: Phase<Ctx>) -> Self {
        self.post_response.push(phase);
        self
    }

    /// Build the pipeline.
    pub fn build(self) -> Pipeline<Ctx> {
        Pipeline {
            pre_request: self.pre_request,
            pre_forward: self.pre_forward,
            post_response: self.post_response,
        }
    }
}

impl<Ctx: Send> Default for PipelineBuilder<Ctx> {
    fn default() -> Self {
        Self::new()
    }
}
