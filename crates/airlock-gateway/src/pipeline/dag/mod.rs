//! Pipeline DAG execution framework.
//!
//! This module provides gateway-specific types built on top of the generic
//! orthic_pipeline framework.
//!
//! ## Architecture
//!
//! ```text
//! Pipeline<PipelineContext>
//!   └── Phase<PipelineContext>
//!         └── Step<PipelineContext>
//!               └── Handler<PipelineContext>
//! ```

mod context;

// Re-export gateway-specific context
pub use context::PipelineContext;

// Re-export generic framework types from orthic_pipeline
pub use orthic_pipeline::{BoxHandler, Execution, Handler, Phase, Pipeline, PipelineBuilder, Step};

// Type aliases for gateway-specific pipeline
pub type GatewayPipeline = Pipeline<PipelineContext>;
pub type GatewayPhase = Phase<PipelineContext>;
pub type GatewayStep = Step<PipelineContext>;
pub type GatewayHandler = BoxHandler<PipelineContext>;

// Re-export OrthicError for handlers
pub use orthic_common::OrthicError;

/// Result type for handler operations.
pub type HandlerResult = Result<(), OrthicError>;
