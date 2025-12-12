//! Dify workflow importer.

use nexus_core::traits::importable::{ImportError, Importable};
use nexus_core::workflow::WorkflowDef;

/// Dify workflow format importer.
pub struct DifyImporter;

impl Importable for DifyImporter {
    fn import(source: &str) -> Result<WorkflowDef, ImportError> {
        // TODO: parse Dify DSL format
        let _ = source;
        Err(ImportError {
            message: "not implemented".into(),
        })
    }

    fn export(workflow: &WorkflowDef) -> Result<String, ImportError> {
        // TODO: export to Dify DSL format
        let _ = workflow;
        Err(ImportError {
            message: "not implemented".into(),
        })
    }
}
