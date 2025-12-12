//! Execution context.

use crate::traits::Value;
use std::collections::HashMap;

/// Execution context for a workflow run.
#[derive(Debug)]
pub struct ExecutionContext {
    pub run_id: String,
    pub workflow_id: String,
    pub variables: HashMap<String, Value>,
    pub node_outputs: HashMap<String, HashMap<String, Value>>,
}

impl ExecutionContext {
    pub fn new(run_id: String, workflow_id: String) -> Self {
        Self {
            run_id,
            workflow_id,
            variables: HashMap::new(),
            node_outputs: HashMap::new(),
        }
    }

    pub fn set_variable(&mut self, key: String, value: Value) {
        self.variables.insert(key, value);
    }

    pub fn get_variable(&self, key: &str) -> Option<&Value> {
        self.variables.get(key)
    }

    pub fn set_node_output(&mut self, node_id: String, outputs: HashMap<String, Value>) {
        self.node_outputs.insert(node_id, outputs);
    }

    pub fn get_node_output(&self, node_id: &str, key: &str) -> Option<&Value> {
        self.node_outputs.get(node_id)?.get(key)
    }
}
