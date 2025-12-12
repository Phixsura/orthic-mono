//! Workflow definition.

use super::{Edge, Node};
use std::collections::HashMap;

/// Workflow definition.
#[derive(Debug, Clone)]
pub struct WorkflowDef {
    pub id: String,
    pub name: String,
    pub version: String,
    pub nodes: HashMap<String, Node>,
    pub edges: Vec<Edge>,
    pub metadata: HashMap<String, String>,
}

impl WorkflowDef {
    pub fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            version: "1.0.0".into(),
            nodes: HashMap::new(),
            edges: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn add_node(&mut self, node: Node) {
        self.nodes.insert(node.id.clone(), node);
    }

    pub fn add_edge(&mut self, edge: Edge) {
        self.edges.push(edge);
    }
}
