//! Execution mode for handlers.

/// Execution mode for handlers within a step or phase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Execution {
    /// Run handlers sequentially, fail fast on first error.
    #[default]
    Sequential,
    /// Run handlers in parallel.
    /// Note: Parallel execution with mutable context requires careful design.
    /// The implementation may fall back to sequential for safety.
    Parallel,
}
