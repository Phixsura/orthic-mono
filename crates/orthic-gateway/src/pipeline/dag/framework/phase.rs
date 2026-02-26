//! Phase containing one or more steps.

use super::step::HandlerTiming;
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

    /// Execute all steps in this phase, returning timing data.
    pub async fn execute(
        &self,
        ctx: &Ctx,
    ) -> (Result<(), Vec<OrthicError>>, Vec<HandlerTiming>) {
        debug!(phase = self.name, "executing phase");

        let (result, mut timings) = match self.execution {
            Execution::Sequential => self.execute_sequential(ctx).await,
            Execution::Parallel => self.execute_parallel(ctx).await,
        };

        // Fill in phase name on all timings
        let phase_name = self.name;
        for t in &mut timings {
            t.phase = phase_name.to_string();
        }

        (result, timings)
    }

    async fn execute_sequential(
        &self,
        ctx: &Ctx,
    ) -> (Result<(), Vec<OrthicError>>, Vec<HandlerTiming>) {
        let mut all_timings = Vec::new();

        for step in &self.steps {
            debug!(phase = self.name, step = step.name(), "executing step");
            let (result, timings) = step.execute(ctx).await;
            all_timings.extend(timings);
            if let Err(e) = result {
                return (Err(e), all_timings);
            }
        }
        (Ok(()), all_timings)
    }

    async fn execute_parallel(
        &self,
        ctx: &Ctx,
    ) -> (Result<(), Vec<OrthicError>>, Vec<HandlerTiming>) {
        debug!(
            phase = self.name,
            step_count = self.steps.len(),
            "executing steps in parallel"
        );

        let phase_name = self.name;

        // Execute all steps concurrently
        let futures: Vec<_> = self
            .steps
            .iter()
            .map(|step| async move {
                debug!(
                    phase = phase_name,
                    step = step.name(),
                    "executing step (parallel)"
                );
                let (result, timings) = step.execute(ctx).await;
                (step.name(), result, timings)
            })
            .collect();

        let results = join_all(futures).await;

        let mut all_timings = Vec::new();
        let mut errors = Vec::new();

        for (name, result, timings) in results {
            all_timings.extend(timings);
            match result {
                Ok(()) => {}
                Err(errs) => {
                    debug!(
                        phase = self.name,
                        step = name,
                        error_count = errs.len(),
                        "step failed in parallel execution"
                    );
                    errors.extend(errs);
                }
            }
        }

        let result = if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        };
        (result, all_timings)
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
