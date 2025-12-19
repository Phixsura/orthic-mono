//! Phase containing one or more steps.

use crate::{Execution, Step};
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

impl<Ctx: Send> Phase<Ctx> {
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
    pub async fn execute(&self, ctx: &mut Ctx) -> Result<(), Vec<OrthicError>> {
        debug!(phase = self.name, "executing phase");

        match self.execution {
            Execution::Sequential => self.execute_sequential(ctx).await,
            Execution::Parallel => {
                // For safety, falls back to sequential with mutable context
                self.execute_sequential(ctx).await
            }
        }
    }

    async fn execute_sequential(&self, ctx: &mut Ctx) -> Result<(), Vec<OrthicError>> {
        for step in &self.steps {
            debug!(phase = self.name, step = step.name(), "executing step");
            step.execute(ctx).await?;
        }
        Ok(())
    }

    /// Notify all steps of success.
    pub async fn notify_success(&self, ctx: &Ctx) {
        for step in &self.steps {
            step.notify_success(ctx).await;
        }
    }

    /// Notify all steps of error.
    pub async fn notify_error(&self, ctx: &Ctx, error: &OrthicError) {
        for step in &self.steps {
            step.notify_error(ctx, error).await;
        }
    }
}
