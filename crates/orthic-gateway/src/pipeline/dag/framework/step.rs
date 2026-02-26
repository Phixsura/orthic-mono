//! Step containing one or more handlers.

use super::{BoxHandler, Execution};
use futures::future::join_all;
use orthic_common::OrthicError;
use std::time::Instant;
use tracing::debug;

/// Timing data for a single handler execution.
#[derive(Clone, Debug, serde::Serialize)]
pub struct HandlerTiming {
    pub phase: String,
    pub step: String,
    pub handler: String,
    pub duration_us: u64,
    pub status: String,
    pub parallel: bool,
}

/// A step in a pipeline phase containing handlers.
///
/// Steps group related handlers together. Within a step, handlers
/// can run sequentially or in parallel depending on the execution mode.
pub struct Step<Ctx> {
    name: &'static str,
    handlers: Vec<BoxHandler<Ctx>>,
    execution: Execution,
}

impl<Ctx: Send + Sync> Step<Ctx> {
    /// Create a new step with the given name.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            handlers: Vec::new(),
            execution: Execution::Sequential,
        }
    }

    /// Create a step with sequential execution.
    pub fn sequential(name: &'static str) -> Self {
        Self::new(name)
    }

    /// Create a step with parallel execution.
    pub fn parallel(name: &'static str) -> Self {
        Self {
            name,
            handlers: Vec::new(),
            execution: Execution::Parallel,
        }
    }

    /// Get the step name.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Add a handler to this step.
    pub fn add_handler(&mut self, handler: BoxHandler<Ctx>) {
        self.handlers.push(handler);
    }

    /// Add a handler (builder pattern).
    pub fn with_handler(mut self, handler: BoxHandler<Ctx>) -> Self {
        self.add_handler(handler);
        self
    }

    /// Execute all handlers in this step, returning timing data.
    pub async fn execute(&self, ctx: &Ctx) -> (Result<(), Vec<OrthicError>>, Vec<HandlerTiming>) {
        debug!(step = self.name, "executing step");

        match self.execution {
            Execution::Sequential => self.execute_sequential(ctx).await,
            Execution::Parallel => self.execute_parallel(ctx).await,
        }
    }

    async fn execute_sequential(
        &self,
        ctx: &Ctx,
    ) -> (Result<(), Vec<OrthicError>>, Vec<HandlerTiming>) {
        let mut timings = Vec::with_capacity(self.handlers.len());

        for handler in &self.handlers {
            debug!(
                step = self.name,
                handler = handler.name(),
                "executing handler"
            );

            let t = Instant::now();
            let result = handler.handle(ctx).await;
            let duration_us = t.elapsed().as_micros() as u64;

            let status = match &result {
                Ok(()) => "ok",
                Err(_) if !handler.required() => "error_optional",
                Err(_) => "error",
            };

            timings.push(HandlerTiming {
                phase: String::new(), // filled by Phase
                step: self.name.to_string(),
                handler: handler.name().to_string(),
                duration_us,
                status: status.to_string(),
                parallel: false,
            });

            if let Err(e) = result {
                if handler.required() {
                    return (Err(vec![e]), timings);
                }
                debug!(
                    step = self.name,
                    handler = handler.name(),
                    error = %e,
                    "optional handler failed, continuing"
                );
            }
        }
        (Ok(()), timings)
    }

    async fn execute_parallel(
        &self,
        ctx: &Ctx,
    ) -> (Result<(), Vec<OrthicError>>, Vec<HandlerTiming>) {
        debug!(
            step = self.name,
            handler_count = self.handlers.len(),
            "executing handlers in parallel"
        );

        let step_name = self.name;

        // Execute all handlers concurrently with timing
        let futures: Vec<_> = self
            .handlers
            .iter()
            .map(|handler| async move {
                debug!(
                    step = step_name,
                    handler = handler.name(),
                    "executing handler (parallel)"
                );
                let t = Instant::now();
                let result = handler.handle(ctx).await;
                let duration_us = t.elapsed().as_micros() as u64;
                (handler.name(), handler.required(), result, duration_us)
            })
            .collect();

        let results = join_all(futures).await;

        let mut timings = Vec::with_capacity(results.len());
        let mut errors = Vec::new();

        for (name, required, result, duration_us) in results {
            let status = match &result {
                Ok(()) => "ok",
                Err(_) if !required => "error_optional",
                Err(_) => "error",
            };

            timings.push(HandlerTiming {
                phase: String::new(), // filled by Phase
                step: self.name.to_string(),
                handler: name.to_string(),
                duration_us,
                status: status.to_string(),
                parallel: true,
            });

            match result {
                Ok(()) => {}
                Err(e) if required => errors.push(e),
                Err(e) => {
                    debug!(
                        step = self.name,
                        handler = name,
                        error = %e,
                        "optional handler failed, continuing"
                    );
                }
            }
        }

        let result = if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        };
        (result, timings)
    }

    /// Notify all handlers of success (parallel).
    pub async fn notify_success(&self, ctx: &Ctx) {
        let futures: Vec<_> = self
            .handlers
            .iter()
            .map(|handler| handler.on_success(ctx))
            .collect();
        join_all(futures).await;
    }

    /// Notify all handlers of error (parallel).
    pub async fn notify_error(&self, ctx: &Ctx, error: &OrthicError) {
        let futures: Vec<_> = self
            .handlers
            .iter()
            .map(|handler| handler.on_error(ctx, error))
            .collect();
        join_all(futures).await;
    }
}
