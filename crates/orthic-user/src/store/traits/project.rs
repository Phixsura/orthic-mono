//! Project storage trait.

use async_trait::async_trait;

use crate::error::UserError;
use crate::types::{Project, ProjectMember};

/// Data for creating a project.
#[derive(Debug, Clone)]
pub struct CreateProject {
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub owner_user_id: Option<String>,
}

/// Project storage trait.
#[async_trait]
pub trait ProjectStore: Send + Sync {
    /// Get a project by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<Project>, UserError>;

    /// Create a new project.
    async fn create(&self, project: CreateProject) -> Result<Project, UserError>;

    /// Delete a project.
    async fn delete(&self, id: &str) -> Result<(), UserError>;

    /// List projects in an organization.
    async fn list_by_org(&self, org_id: &str) -> Result<Vec<Project>, UserError>;

    /// Get project members.
    async fn get_members(&self, project_id: &str) -> Result<Vec<ProjectMember>, UserError>;

    /// Add a member to a project.
    async fn add_member(
        &self,
        project_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<ProjectMember, UserError>;

    /// Remove a member from a project.
    async fn remove_member(&self, project_id: &str, user_id: &str) -> Result<(), UserError>;
}
