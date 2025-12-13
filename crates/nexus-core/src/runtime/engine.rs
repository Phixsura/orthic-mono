//! Workflow execution engine.

use super::ExecutionContext;
use crate::workflow::WorkflowDef;
use orthic_telemetry::info_;

/// Execution status.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExecutionStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// Workflow execution engine.
pub struct Engine {
    // TODO: node runners registry
}

impl Engine {
    pub fn new() -> Self {
        Self {}
    }

    /// Execute a workflow.
    pub async fn execute(
        &self,
        workflow: &WorkflowDef,
        ctx: &mut ExecutionContext,
    ) -> Result<(), String> {
        info_!(
            workflow_id = %workflow.id,
            run_id = %ctx.run_id,
            "starting workflow execution"
        );

        // TODO: topological sort of nodes
        // TODO: execute nodes in order
        // TODO: handle conditions and branches

        info_!(
            workflow_id = %workflow.id,
            run_id = %ctx.run_id,
            "workflow execution completed"
        );

        Ok(())
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
