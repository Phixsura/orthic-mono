//! Approval request.

use std::time::SystemTime;

/// Approval status.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
}

/// Approval request.
#[derive(Debug, Clone)]
pub struct ApprovalRequest {
    pub id: String,
    pub workflow_run_id: String,
    pub node_id: String,
    pub title: String,
    pub description: String,
    pub approvers: Vec<String>,
    pub status: ApprovalStatus,
    pub created_at: SystemTime,
    pub responded_by: Option<String>,
    pub responded_at: Option<SystemTime>,
}

impl ApprovalRequest {
    pub fn new(
        id: String,
        workflow_run_id: String,
        node_id: String,
        title: String,
        approvers: Vec<String>,
    ) -> Self {
        Self {
            id,
            workflow_run_id,
            node_id,
            title,
            description: String::new(),
            approvers,
            status: ApprovalStatus::Pending,
            created_at: SystemTime::now(),
            responded_by: None,
            responded_at: None,
        }
    }

    pub fn approve(&mut self, user: String) {
        self.status = ApprovalStatus::Approved;
        self.responded_by = Some(user);
        self.responded_at = Some(SystemTime::now());
    }

    pub fn reject(&mut self, user: String) {
        self.status = ApprovalStatus::Rejected;
        self.responded_by = Some(user);
        self.responded_at = Some(SystemTime::now());
    }
}
