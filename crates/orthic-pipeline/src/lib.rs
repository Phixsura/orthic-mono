//! Generic DAG pipeline framework for request processing.
//!
//! This crate provides a flexible pipeline framework that allows building
//! processing pipelines as Directed Acyclic Graphs (DAGs). Each pipeline
//! consists of phases that contain steps, and steps contain handlers.
//!
//! # Architecture
//!
//! ```text
//! Pipeline
//!   └── Phase (pre_request, pre_forward, post_response)
//!         └── Step (logical group)
//!               └── Handler (actual processing unit)
//! ```
//!
//! # Example
//!
//! ```ignore
//! use orthic_pipeline::{Pipeline, Phase, Step, Handler};
//! use orthic_common::OrthicError;
//!
//! // Define your context type
//! struct MyContext {
//!     request_id: String,
//!     data: HashMap<String, String>,
//! }
//!
//! // Implement a handler
//! struct MyHandler;
//!
//! #[async_trait]
//! impl Handler<MyContext> for MyHandler {
//!     fn name(&self) -> &'static str { "my_handler" }
//!     async fn handle(&self, ctx: &mut MyContext) -> Result<(), OrthicError> {
//!         ctx.data.insert("key".into(), "value".into());
//!         Ok(())
//!     }
//! }
//!
//! // Build the pipeline
//! let pipeline = Pipeline::builder()
//!     .pre_request(Phase::sequential("auth").with_step(
//!         Step::new("validate").with_handler(Box::new(MyHandler))
//!     ))
//!     .build();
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
pub use step::Step;
