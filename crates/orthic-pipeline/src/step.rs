//! Step containing one or more handlers.

use crate::{BoxHandler, Execution};
use orthic_common::OrthicError;
use tracing::debug;

/// A step in a pipeline phase containing handlers.
///
/// Steps group related handlers together. Within a step, handlers
/// can run sequentially or in parallel depending on the execution mode.
pub struct Step<Ctx> {
    name: &'static str,
    handlers: Vec<BoxHandler<Ctx>>,
    execution: Execution,
}

impl<Ctx: Send> Step<Ctx> {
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

    /// Execute all handlers in this step.
    pub async fn execute(&self, ctx: &mut Ctx) -> Result<(), Vec<OrthicError>> {
        debug!(step = self.name, "executing step");

        match self.execution {
            Execution::Sequential => self.execute_sequential(ctx).await,
            Execution::Parallel => {
                // For safety, parallel execution falls back to sequential
                // when we have mutable context. True parallel requires
                // immutable or cloneable context.
                self.execute_sequential(ctx).await
            }
        }
    }

    async fn execute_sequential(&self, ctx: &mut Ctx) -> Result<(), Vec<OrthicError>> {
        for handler in &self.handlers {
            debug!(
                step = self.name,
                handler = handler.name(),
                "executing handler"
            );

            if let Err(e) = handler.handle(ctx).await {
                if handler.required() {
                    return Err(vec![e]);
                }
                debug!(
                    step = self.name,
                    handler = handler.name(),
                    error = %e,
                    "optional handler failed, continuing"
                );
            }
        }
        Ok(())
    }

    /// Notify all handlers of success.
    pub async fn notify_success(&self, ctx: &Ctx) {
        for handler in &self.handlers {
            handler.on_success(ctx).await;
        }
    }

    /// Notify all handlers of error.
    pub async fn notify_error(&self, ctx: &Ctx, error: &OrthicError) {
        for handler in &self.handlers {
            handler.on_error(ctx, error).await;
        }
    }
}
