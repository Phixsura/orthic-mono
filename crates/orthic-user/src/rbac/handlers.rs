//! HTTP handlers for RBAC operations.
//!
//! Provides request/response types for role and permission management.

use std::sync::Arc;

use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};

use super::{CreateRoleInput, RbacService, RoleStore, UpdateRoleInput};
use crate::error::RbacError;
use crate::types::{Permission, Role, RoleAssignment};

// ============================================================
// Request/Response Types
// ============================================================

/// Request to list roles.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ListRolesRequest {
    /// Organization ID (None for system roles only).
    #[serde(default)]
    pub organization_id: Option<String>,
}

/// Response listing roles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListRolesResponse {
    /// List of roles.
    pub roles: Vec<RoleInfo>,
}

/// Role info for listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleInfo {
    /// Role ID.
    pub id: String,

    /// Role name.
    pub name: String,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    /// Description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Role type (builtin or custom).
    pub role_type: String,

    /// Whether this is a system-wide role.
    pub is_system: bool,

    /// Whether the role is enabled.
    pub is_enabled: bool,
}

impl From<Role> for RoleInfo {
    fn from(role: Role) -> Self {
        Self {
            id: role.id,
            name: role.name,
            display_name: role.display_name,
            description: role.description,
            role_type: role.role_type,
            is_system: role.organization_id.is_none(),
            is_enabled: role.is_enabled,
        }
    }
}

/// Request to get role details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetRoleRequest {
    /// Role ID.
    pub role_id: String,
}

/// Response with role details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetRoleResponse {
    /// Role info.
    pub role: RoleInfo,

    /// Permissions granted by this role.
    pub permissions: Vec<PermissionInfo>,
}

/// Permission info for listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionInfo {
    /// Permission ID.
    pub id: String,

    /// Full permission name (e.g., "endpoint.create").
    pub name: String,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    /// Resource type.
    pub resource_type: String,

    /// Action.
    pub action: String,

    /// Category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

impl From<Permission> for PermissionInfo {
    fn from(perm: Permission) -> Self {
        Self {
            id: perm.id,
            name: perm.name,
            display_name: perm.display_name,
            resource_type: perm.resource_type,
            action: perm.action,
            category: perm.category,
        }
    }
}

/// Request to assign a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignRoleRequest {
    /// User to assign the role to.
    pub user_id: String,

    /// Role ID to assign.
    pub role_id: String,

    /// Scope type (system, organization, project).
    pub scope_type: String,

    /// Scope ID (org_id or project_id, required for non-system scope).
    #[serde(default)]
    pub scope_id: Option<String>,
}

/// Response from assigning a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignRoleResponse {
    /// The created role assignment.
    pub assignment: RoleAssignmentInfo,
}

/// Role assignment info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleAssignmentInfo {
    /// Assignment ID.
    pub id: String,

    /// User ID.
    pub user_id: String,

    /// Role ID.
    pub role_id: String,

    /// Scope type.
    pub scope_type: String,

    /// Scope ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope_id: Option<String>,

    /// Whether the assignment is active.
    pub is_active: bool,
}

impl From<RoleAssignment> for RoleAssignmentInfo {
    fn from(ra: RoleAssignment) -> Self {
        Self {
            id: ra.id,
            user_id: ra.user_id,
            role_id: ra.role_id,
            scope_type: ra.scope_type,
            scope_id: ra.scope_id,
            is_active: ra.is_active,
        }
    }
}

/// Request to revoke a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevokeRoleRequest {
    /// Assignment ID to revoke.
    pub assignment_id: String,
}

/// Response from revoking a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevokeRoleResponse {
    /// Success message.
    pub message: String,
}

/// Request to get user's roles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetUserRolesRequest {
    /// User ID.
    pub user_id: String,

    /// Organization context (optional).
    #[serde(default)]
    pub organization_id: Option<String>,
}

/// Response with user's roles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetUserRolesResponse {
    /// User's role assignments.
    pub assignments: Vec<RoleAssignmentInfo>,
}

/// Request to check permission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckPermissionRequest {
    /// User ID.
    pub user_id: String,

    /// Permission to check.
    pub permission: String,

    /// Organization context (optional).
    #[serde(default)]
    pub organization_id: Option<String>,
}

/// Response from permission check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckPermissionResponse {
    /// Whether permission is granted.
    pub allowed: bool,

    /// Role that granted the permission (if allowed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub granted_by: Option<String>,

    /// Reason for denial (if denied).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

// ============================================================
// P2: Custom Role CRUD Request/Response Types
// ============================================================

/// Request to create a custom role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRoleRequest {
    /// Organization ID (None for system-wide role).
    #[serde(default)]
    pub organization_id: Option<String>,

    /// Role name (must be unique within org scope).
    pub name: String,

    /// Display name.
    #[serde(default)]
    pub display_name: Option<String>,

    /// Description.
    #[serde(default)]
    pub description: Option<String>,
}

/// Response from creating a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRoleResponse {
    /// The created role.
    pub role: RoleInfo,
}

/// Request to update a custom role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRoleRequest {
    /// Role ID.
    pub role_id: String,

    /// New display name.
    #[serde(default)]
    pub display_name: Option<String>,

    /// New description.
    #[serde(default)]
    pub description: Option<String>,

    /// Enable or disable the role.
    #[serde(default)]
    pub is_enabled: Option<bool>,
}

/// Response from updating a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRoleResponse {
    /// The updated role.
    pub role: RoleInfo,
}

/// Request to delete a custom role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteRoleRequest {
    /// Role ID.
    pub role_id: String,
}

/// Response from deleting a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteRoleResponse {
    /// Success message.
    pub message: String,
}

/// Request to add permission to a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddPermissionRequest {
    /// Role ID.
    pub role_id: String,

    /// Permission name (e.g., "endpoint.create").
    pub permission_name: String,
}

/// Response from adding permission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddPermissionResponse {
    /// Success message.
    pub message: String,
}

/// Request to remove permission from a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemovePermissionRequest {
    /// Role ID.
    pub role_id: String,

    /// Permission name (e.g., "endpoint.create").
    pub permission_name: String,
}

/// Response from removing permission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemovePermissionResponse {
    /// Success message.
    pub message: String,
}

/// Request to check permission with inheritance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckPermissionInheritanceRequest {
    /// User ID.
    pub user_id: String,

    /// Permission to check.
    pub permission: String,

    /// Organization context (optional).
    #[serde(default)]
    pub organization_id: Option<String>,

    /// Project context (optional, for project-level permission check).
    #[serde(default)]
    pub project_id: Option<String>,
}

// ============================================================
// Handler
// ============================================================

/// RBAC HTTP handler.
pub struct RbacHandler<S: RoleStore> {
    service: Arc<RbacService<S>>,
}

impl<S: RoleStore + 'static> RbacHandler<S> {
    /// Create a new RBAC handler.
    pub fn new(service: Arc<RbacService<S>>) -> Self {
        Self { service }
    }

    /// List roles.
    pub async fn list_roles(&self, req: ListRolesRequest) -> Result<ListRolesResponse, RbacError> {
        debug_!(org_id = ?req.organization_id, "Listing roles");

        let roles = self
            .service
            .list_roles(req.organization_id.as_deref())
            .await?;

        debug_!(count = roles.len(), "Roles listed");
        Ok(ListRolesResponse {
            roles: roles.into_iter().map(RoleInfo::from).collect(),
        })
    }

    /// Get role details with permissions.
    pub async fn get_role(&self, req: GetRoleRequest) -> Result<GetRoleResponse, RbacError> {
        debug_!(role_id = %req.role_id, "Getting role details");

        let role = self
            .service
            .get_role(&req.role_id)
            .await?
            .ok_or_else(|| {
                warn_!(role_id = %req.role_id, "Role not found");
                RbacError::RoleNotFound(req.role_id.clone())
            })?;

        let permissions = self.service.get_role_permissions(&req.role_id).await?;

        Ok(GetRoleResponse {
            role: RoleInfo::from(role),
            permissions: permissions.into_iter().map(PermissionInfo::from).collect(),
        })
    }

    /// Assign a role to a user.
    pub async fn assign_role(
        &self,
        req: AssignRoleRequest,
        assigned_by: Option<&str>,
    ) -> Result<AssignRoleResponse, RbacError> {
        debug_!(user_id = %req.user_id, role_id = %req.role_id, scope_type = %req.scope_type, "Assigning role via handler");

        let assignment = self
            .service
            .assign_role(
                &req.user_id,
                &req.role_id,
                &req.scope_type,
                req.scope_id.as_deref(),
                assigned_by,
            )
            .await?;

        info_!(user_id = %req.user_id, role_id = %req.role_id, "Role assigned via handler");
        Ok(AssignRoleResponse {
            assignment: RoleAssignmentInfo::from(assignment),
        })
    }

    /// Revoke a role assignment.
    pub async fn revoke_role(
        &self,
        req: RevokeRoleRequest,
    ) -> Result<RevokeRoleResponse, RbacError> {
        debug_!(assignment_id = %req.assignment_id, "Revoking role via handler");

        self.service.revoke_role(&req.assignment_id).await?;

        info_!(assignment_id = %req.assignment_id, "Role revoked via handler");
        Ok(RevokeRoleResponse {
            message: format!("Role assignment {} revoked", req.assignment_id),
        })
    }

    /// Get user's roles.
    pub async fn get_user_roles(
        &self,
        req: GetUserRolesRequest,
    ) -> Result<GetUserRolesResponse, RbacError> {
        debug_!(user_id = %req.user_id, org_id = ?req.organization_id, "Getting user roles");

        let assignments = self
            .service
            .get_user_roles(&req.user_id, req.organization_id.as_deref())
            .await?;

        debug_!(user_id = %req.user_id, count = assignments.len(), "User roles retrieved");
        Ok(GetUserRolesResponse {
            assignments: assignments
                .into_iter()
                .map(RoleAssignmentInfo::from)
                .collect(),
        })
    }

    /// Check if user has a permission.
    pub async fn check_permission(
        &self,
        req: CheckPermissionRequest,
    ) -> Result<CheckPermissionResponse, RbacError> {
        debug_!(user_id = %req.user_id, permission = %req.permission, org_id = ?req.organization_id, "Checking permission");

        let allowed = self
            .service
            .has_permission(
                &req.user_id,
                req.organization_id.as_deref(),
                &req.permission,
            )
            .await?;

        debug_!(user_id = %req.user_id, permission = %req.permission, allowed = allowed, "Permission check complete");
        Ok(CheckPermissionResponse {
            allowed,
            granted_by: None, // Could be enhanced to track which role granted
            reason: if allowed {
                None
            } else {
                Some(format!("Permission '{}' not granted", req.permission))
            },
        })
    }

    // ========================================================
    // P2: Custom Role CRUD Handlers
    // ========================================================

    /// Create a custom role.
    pub async fn create_role(
        &self,
        req: CreateRoleRequest,
    ) -> Result<CreateRoleResponse, RbacError> {
        debug_!(name = %req.name, org_id = ?req.organization_id, "Creating custom role via handler");

        let input = CreateRoleInput {
            organization_id: req.organization_id,
            name: req.name.clone(),
            display_name: req.display_name,
            description: req.description,
        };

        let role = self.service.create_role(input).await?;

        info_!(role_id = %role.id, name = %req.name, "Custom role created via handler");
        Ok(CreateRoleResponse {
            role: RoleInfo::from(role),
        })
    }

    /// Update a custom role.
    pub async fn update_role(
        &self,
        req: UpdateRoleRequest,
    ) -> Result<UpdateRoleResponse, RbacError> {
        debug_!(role_id = %req.role_id, "Updating custom role via handler");

        let input = UpdateRoleInput {
            display_name: req.display_name,
            description: req.description,
            is_enabled: req.is_enabled,
        };

        let role = self.service.update_role(&req.role_id, input).await?;

        info_!(role_id = %req.role_id, "Custom role updated via handler");
        Ok(UpdateRoleResponse {
            role: RoleInfo::from(role),
        })
    }

    /// Delete a custom role.
    pub async fn delete_role(
        &self,
        req: DeleteRoleRequest,
    ) -> Result<DeleteRoleResponse, RbacError> {
        debug_!(role_id = %req.role_id, "Deleting custom role via handler");

        self.service.delete_role(&req.role_id).await?;

        info_!(role_id = %req.role_id, "Custom role deleted via handler");
        Ok(DeleteRoleResponse {
            message: format!("Role {} deleted", req.role_id),
        })
    }

    /// Add a permission to a role.
    pub async fn add_permission(
        &self,
        req: AddPermissionRequest,
    ) -> Result<AddPermissionResponse, RbacError> {
        debug_!(role_id = %req.role_id, permission = %req.permission_name, "Adding permission via handler");

        self.service
            .add_permission_to_role(&req.role_id, &req.permission_name)
            .await?;

        info_!(role_id = %req.role_id, permission = %req.permission_name, "Permission added via handler");
        Ok(AddPermissionResponse {
            message: format!(
                "Permission '{}' added to role {}",
                req.permission_name, req.role_id
            ),
        })
    }

    /// Remove a permission from a role.
    pub async fn remove_permission(
        &self,
        req: RemovePermissionRequest,
    ) -> Result<RemovePermissionResponse, RbacError> {
        debug_!(role_id = %req.role_id, permission = %req.permission_name, "Removing permission via handler");

        self.service
            .remove_permission_from_role(&req.role_id, &req.permission_name)
            .await?;

        info_!(role_id = %req.role_id, permission = %req.permission_name, "Permission removed via handler");
        Ok(RemovePermissionResponse {
            message: format!(
                "Permission '{}' removed from role {}",
                req.permission_name, req.role_id
            ),
        })
    }

    /// Check permission with inheritance (org → project).
    pub async fn check_permission_with_inheritance(
        &self,
        req: CheckPermissionInheritanceRequest,
    ) -> Result<CheckPermissionResponse, RbacError> {
        let allowed = self
            .service
            .has_permission_with_inheritance(
                &req.user_id,
                req.organization_id.as_deref(),
                req.project_id.as_deref(),
                &req.permission,
            )
            .await?;

        Ok(CheckPermissionResponse {
            allowed,
            granted_by: None,
            reason: if allowed {
                None
            } else {
                Some(format!("Permission '{}' not granted", req.permission))
            },
        })
    }
}
