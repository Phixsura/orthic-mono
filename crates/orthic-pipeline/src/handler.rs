//! Handler trait for pipeline processing units.

use async_trait::async_trait;
use orthic_common::OrthicError;

/// A boxed handler for a specific context type.
pub type BoxHandler<Ctx> = Box<dyn Handler<Ctx>>;

/// Handler trait for processing pipeline steps.
///
/// Handlers are the actual processing units in a pipeline. They receive
/// a mutable context and can read/write data to it.
///
/// # Type Parameter
///
/// - `Ctx`: The context type that handlers operate on. This allows
///   different applications to define their own context types with
///   domain-specific fields.
#[async_trait]
pub trait Handler<Ctx>: Send + Sync
where
    Ctx: Send,
{
    /// Returns the handler name for logging/debugging.
    fn name(&self) -> &'static str;

    /// Execute the handler logic.
    ///
    /// Returns `Ok(())` on success, or `Err(OrthicError)` on failure.
    async fn handle(&self, ctx: &mut Ctx) -> Result<(), OrthicError>;

    /// Called when the overall request succeeds.
    ///
    /// Use this for cleanup, metrics, or success-specific logic.
    async fn on_success(&self, _ctx: &Ctx) {}

    /// Called when the overall request fails.
    ///
    /// Use this for rollback, cleanup, or error-specific logic.
    async fn on_error(&self, _ctx: &Ctx, _error: &OrthicError) {}

    /// Whether this handler is required.
    ///
    /// If `true` (default), errors from this handler will fail the step.
    /// If `false`, errors are logged but the step continues.
    fn required(&self) -> bool {
        true
    }
}
