//! Generic DAG pipeline framework for request processing.
//!
//! Provides a flexible pipeline framework that allows building
//! processing pipelines as Directed Acyclic Graphs (DAGs).
//!
//! # Architecture
//!
//! ```text
//! Pipeline
//!   └── Phase (pre_request, pre_forward, post_response)
//!         └── Step (logical group)
//!               └── Handler (actual processing unit)
//! ```

mod error;
mod execution;
mod handler;
mod phase;
mod pipeline;
mod step;

pub use error::PipelineError;
pub use execution::Execution;
pub use handler::{BoxHandler, Handler};
pub use phase::Phase;
pub use pipeline::{Pipeline, PipelineBuilder};
pub use step::{HandlerTiming, Step};
