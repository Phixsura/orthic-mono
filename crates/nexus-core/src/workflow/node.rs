//! Workflow node definition.

use std::collections::HashMap;

/// Node type.
#[derive(Debug, Clone)]
pub enum NodeType {
    Start,
    End,
    LLM,
    Tool,
    Condition,
    Loop,
    Parallel,
    Approval,
    Custom(String),
}

/// Workflow node.
#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub node_type: NodeType,
    pub config: HashMap<String, String>,
}

impl Node {
    pub fn new(id: String, name: String, node_type: NodeType) -> Self {
        Self {
            id,
            name,
            node_type,
            config: HashMap::new(),
        }
    }

    pub fn with_config(mut self, key: &str, value: &str) -> Self {
        self.config.insert(key.into(), value.into());
        self
    }
}
