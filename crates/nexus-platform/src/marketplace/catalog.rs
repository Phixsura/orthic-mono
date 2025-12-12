//! Workflow catalog.

use std::collections::HashMap;
use std::sync::Mutex;

/// Workflow catalog entry.
#[derive(Debug, Clone)]
pub struct WorkflowEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub tags: Vec<String>,
}

/// Workflow catalog.
pub struct WorkflowCatalog {
    entries: Mutex<HashMap<String, WorkflowEntry>>,
}

impl WorkflowCatalog {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn publish(&self, entry: WorkflowEntry) {
        let mut entries = self.entries.lock().unwrap();
        entries.insert(entry.id.clone(), entry);
    }

    pub fn get(&self, id: &str) -> Option<WorkflowEntry> {
        let entries = self.entries.lock().unwrap();
        entries.get(id).cloned()
    }

    pub fn search(&self, query: &str) -> Vec<WorkflowEntry> {
        let entries = self.entries.lock().unwrap();
        entries
            .values()
            .filter(|e| e.name.contains(query) || e.description.contains(query))
            .cloned()
            .collect()
    }
}

impl Default for WorkflowCatalog {
    fn default() -> Self {
        Self::new()
    }
}
