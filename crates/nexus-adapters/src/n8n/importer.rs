//! n8n workflow importer.

use nexus_core::traits::importable::{ImportError, Importable};
use nexus_core::workflow::WorkflowDef;

/// n8n workflow format importer.
pub struct N8nImporter;

impl Importable for N8nImporter {
    fn import(source: &str) -> Result<WorkflowDef, ImportError> {
        // TODO: parse n8n JSON format
        let _ = source;
        Err(ImportError {
            message: "not implemented".into(),
        })
    }

    fn export(workflow: &WorkflowDef) -> Result<String, ImportError> {
        // TODO: export to n8n JSON format
        let _ = workflow;
        Err(ImportError {
            message: "not implemented".into(),
        })
    }
}
