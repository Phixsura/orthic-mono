//! The main Pipeline structure.

use super::error::PipelineError;
use super::step::HandlerTiming;
use super::Phase;
use orthic_common::OrthicError;
use tracing::{debug, warn};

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

impl<Ctx: Send + Sync> Pipeline<Ctx> {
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

    /// Execute pre-request phases, returning handler timings on success.
    ///
    /// This includes authentication, rate limiting, and content filtering.
    pub async fn execute_pre_request(
        &self,
        ctx: &Ctx,
    ) -> Result<Vec<HandlerTiming>, PipelineError> {
        debug!("executing pre_request phases");
        let mut all_timings = Vec::new();

        for phase in &self.pre_request {
            let (result, timings) = phase.execute(ctx).await;
            all_timings.extend(timings);
            result.map_err(first_error)?;
        }

        Ok(all_timings)
    }

    /// Execute pre-forward phases, returning handler timings on success.
    ///
    /// This includes quota and credit checks.
    pub async fn execute_pre_forward(
        &self,
        ctx: &Ctx,
    ) -> Result<Vec<HandlerTiming>, PipelineError> {
        debug!("executing pre_forward phases");
        let mut all_timings = Vec::new();

        for phase in &self.pre_forward {
            let (result, timings) = phase.execute(ctx).await;
            all_timings.extend(timings);
            result.map_err(first_error)?;
        }

        Ok(all_timings)
    }

    /// Execute post-response phases, returning handler timings.
    ///
    /// This includes billing, usage recording, and audit logging.
    /// Errors in post-response are logged but don't fail the request.
    pub async fn execute_post_response(&self, ctx: &Ctx) -> Vec<HandlerTiming> {
        debug!("executing post_response phases");
        let mut all_timings = Vec::new();

        for phase in &self.post_response {
            let (result, timings) = phase.execute(ctx).await;
            all_timings.extend(timings);
            if let Err(errors) = result {
                for e in errors {
                    warn!(
                        phase = phase.name(),
                        error = %e,
                        "post_response phase error (non-fatal)"
                    );
                }
            }
        }

        all_timings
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
    pub async fn notify_error(&self, ctx: &Ctx, error: &OrthicError) {
        for phase in &self.pre_request {
            phase.notify_error(ctx, error).await;
        }
        for phase in &self.pre_forward {
            phase.notify_error(ctx, error).await;
        }
    }
}

impl<Ctx: Send + Sync> Default for Pipeline<Ctx> {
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

impl<Ctx: Send + Sync> PipelineBuilder<Ctx> {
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

impl<Ctx: Send + Sync> Default for PipelineBuilder<Ctx> {
    fn default() -> Self {
        Self::new()
    }
}

/// Extract the first error from a phase error vector, or create a fallback.
fn first_error(errors: Vec<OrthicError>) -> PipelineError {
    match errors.into_iter().next() {
        Some(e) => PipelineError::Step(e),
        None => PipelineError::Step(OrthicError::internal(
            "pipeline phase failed with no error details",
        )),
    }
}
