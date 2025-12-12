//! Runnable trait for workflow nodes.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

/// Value type for node inputs/outputs.
#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    List(Vec<Value>),
    Map(HashMap<String, Value>),
}

/// Node context.
#[derive(Debug)]
pub struct NodeContext {
    pub workflow_id: String,
    pub node_id: String,
    pub inputs: HashMap<String, Value>,
}

/// Node output.
#[derive(Debug)]
pub struct NodeOutput {
    pub values: HashMap<String, Value>,
}

/// Runnable node trait.
pub trait Runnable: Send + Sync {
    fn run(
        &self,
        ctx: NodeContext,
    ) -> Pin<Box<dyn Future<Output = Result<NodeOutput, String>> + Send + '_>>;
}
