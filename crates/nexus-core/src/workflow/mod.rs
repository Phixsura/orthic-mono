//! Workflow definition and parsing.

mod definition;
mod edge;
mod node;

pub use definition::WorkflowDef;
pub use edge::Edge;
pub use node::{Node, NodeType};
