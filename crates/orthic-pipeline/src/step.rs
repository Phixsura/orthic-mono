//! Step containing one or more handlers.

use crate::{BoxHandler, Execution};
use futures::future::join_all;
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

    /// Execute all handlers in this step.
    pub async fn execute(&self, ctx: &Ctx) -> Result<(), Vec<OrthicError>> {
        debug!(step = self.name, "executing step");

        match self.execution {
            Execution::Sequential => self.execute_sequential(ctx).await,
            Execution::Parallel => self.execute_parallel(ctx).await,
        }
    }

    async fn execute_sequential(&self, ctx: &Ctx) -> Result<(), Vec<OrthicError>> {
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

    async fn execute_parallel(&self, ctx: &Ctx) -> Result<(), Vec<OrthicError>> {
        debug!(
            step = self.name,
            handler_count = self.handlers.len(),
            "executing handlers in parallel"
        );

        // Execute all handlers concurrently
        let futures: Vec<_> = self
            .handlers
            .iter()
            .map(|handler| async move {
                debug!(
                    step = self.name,
                    handler = handler.name(),
                    "executing handler (parallel)"
                );
                (
                    handler.name(),
                    handler.required(),
                    handler.handle(ctx).await,
                )
            })
            .collect();

        let results = join_all(futures).await;

        // Collect errors from required handlers
        let errors: Vec<OrthicError> = results
            .into_iter()
            .filter_map(|(name, required, result)| match result {
                Ok(()) => None,
                Err(e) if required => Some(e),
                Err(e) => {
                    debug!(
                        step = self.name,
                        handler = name,
                        error = %e,
                        "optional handler failed, continuing"
                    );
                    None
                }
            })
            .collect();

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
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
