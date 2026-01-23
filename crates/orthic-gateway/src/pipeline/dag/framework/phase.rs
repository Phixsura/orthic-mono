//! Phase containing one or more steps.

use super::{Execution, Step};
use futures::future::join_all;
use orthic_common::OrthicError;
use tracing::debug;

/// A phase in the pipeline containing steps.
///
/// Phases organize steps into logical groups (e.g., PreRequest, Forward, PostResponse).
/// Each phase can have multiple steps that run sequentially or in parallel.
pub struct Phase<Ctx> {
    name: &'static str,
    steps: Vec<Step<Ctx>>,
    execution: Execution,
}

impl<Ctx: Send + Sync> Phase<Ctx> {
    /// Create a new phase with the given name and execution mode.
    pub fn new(name: &'static str, execution: Execution) -> Self {
        Self {
            name,
            steps: Vec::new(),
            execution,
        }
    }

    /// Create a phase with sequential execution.
    pub fn sequential(name: &'static str) -> Self {
        Self::new(name, Execution::Sequential)
    }

    /// Create a phase with parallel execution.
    pub fn parallel(name: &'static str) -> Self {
        Self::new(name, Execution::Parallel)
    }

    /// Get the phase name.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Add a step to this phase.
    pub fn add_step(&mut self, step: Step<Ctx>) {
        self.steps.push(step);
    }

    /// Add a step (builder pattern).
    pub fn with_step(mut self, step: Step<Ctx>) -> Self {
        self.add_step(step);
        self
    }

    /// Execute all steps in this phase.
    pub async fn execute(&self, ctx: &Ctx) -> Result<(), Vec<OrthicError>> {
        debug!(phase = self.name, "executing phase");

        match self.execution {
            Execution::Sequential => self.execute_sequential(ctx).await,
            Execution::Parallel => self.execute_parallel(ctx).await,
        }
    }

    async fn execute_sequential(&self, ctx: &Ctx) -> Result<(), Vec<OrthicError>> {
        for step in &self.steps {
            debug!(phase = self.name, step = step.name(), "executing step");
            step.execute(ctx).await?;
        }
        Ok(())
    }

    async fn execute_parallel(&self, ctx: &Ctx) -> Result<(), Vec<OrthicError>> {
        debug!(
            phase = self.name,
            step_count = self.steps.len(),
            "executing steps in parallel"
        );

        // Execute all steps concurrently
        let futures: Vec<_> = self
            .steps
            .iter()
            .map(|step| async move {
                debug!(
                    phase = self.name,
                    step = step.name(),
                    "executing step (parallel)"
                );
                (step.name(), step.execute(ctx).await)
            })
            .collect();

        let results = join_all(futures).await;

        // Collect all errors from all steps
        let errors: Vec<OrthicError> = results
            .into_iter()
            .filter_map(|(name, result)| match result {
                Ok(()) => None,
                Err(errs) => {
                    debug!(
                        phase = self.name,
                        step = name,
                        error_count = errs.len(),
                        "step failed in parallel execution"
                    );
                    Some(errs)
                }
            })
            .flatten()
            .collect();

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Notify all steps of success (parallel).
    pub async fn notify_success(&self, ctx: &Ctx) {
        let futures: Vec<_> = self
            .steps
            .iter()
            .map(|step| step.notify_success(ctx))
            .collect();
        join_all(futures).await;
    }

    /// Notify all steps of error (parallel).
    pub async fn notify_error(&self, ctx: &Ctx, error: &OrthicError) {
        let futures: Vec<_> = self
            .steps
            .iter()
            .map(|step| step.notify_error(ctx, error))
            .collect();
        join_all(futures).await;
    }
}
