//! Importable trait for workflow conversion.

use crate::workflow::WorkflowDef;

/// Workflow import error.
#[derive(Debug)]
pub struct ImportError {
    pub message: String,
}

/// Importable workflow format.
pub trait Importable {
    /// Import workflow from source format.
    fn import(source: &str) -> Result<WorkflowDef, ImportError>;

    /// Export workflow to target format.
    fn export(workflow: &WorkflowDef) -> Result<String, ImportError>;
}
