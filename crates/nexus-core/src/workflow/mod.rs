//! Workflow definition and parsing.

mod definition;
mod node;
mod edge;

pub use definition::WorkflowDef;
pub use node::{Node, NodeType};
pub use edge::Edge;
