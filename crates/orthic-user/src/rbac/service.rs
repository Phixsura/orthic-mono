//! RBAC Service implementation.
//!
//! Provides permission checking and role management for orthic-user.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use orthic_telemetry::{debug_, info_, warn_};

use super::{
    default_permissions_for_role, scope_types, CreateRoleInput, PermissionChecker,
    PermissionContext, PermissionResult, RoleStore, RoleType, UpdateRoleInput,
};
use crate::error::RbacError;
use crate::types::{Permission, Role, RoleAssignment};

// ============================================================
// RbacService
// ============================================================

/// RBAC service for permission checking and role management.
#[derive(Clone)]
pub struct RbacService<S: RoleStore> {
    store: Arc<S>,
}

impl<S: RoleStore> RbacService<S> {
    /// Create a new RBAC service with the given store.
    pub fn new(store: Arc<S>) -> Self {
        Self { store }
    }

    // ========================================================
    // Role Management
    // ========================================================

    /// Get a role by ID.
    pub async fn get_role(&self, role_id: &str) -> Result<Option<Role>, RbacError> {
        self.store.get_role_by_id(role_id).await
    }

    /// Get a role by name within an organization context.
    pub async fn get_role_by_name(
        &self,
        org_id: Option<&str>,
        name: &str,
    ) -> Result<Option<Role>, RbacError> {
        self.store.get_role_by_name(org_id, name).await
    }

    /// List all roles for an organization (including system roles).
    pub async fn list_roles(&self, org_id: Option<&str>) -> Result<Vec<Role>, RbacError> {
        self.store.list_roles(org_id).await
    }

    /// Get permissions for a role.
    pub async fn get_role_permissions(&self, role_id: &str) -> Result<Vec<Permission>, RbacError> {
        self.store.get_role_permissions(role_id).await
    }

    // ========================================================
    // Role Assignment
    // ========================================================

    /// Assign a role to a user.
    pub async fn assign_role(
        &self,
        user_id: &str,
        role_id: &str,
        scope_type: &str,
        scope_id: Option<&str>,
        assigned_by: Option<&str>,
    ) -> Result<RoleAssignment, RbacError> {
        debug_!(user_id = %user_id, role_id = %role_id, scope_type = %scope_type, "Assigning role");

        let role = self
            .store
            .get_role_by_id(role_id)
            .await?
            .ok_or_else(|| {
                warn_!(role_id = %role_id, "Role not found for assignment");
                RbacError::RoleNotFound(role_id.to_string())
            })?;

        self.validate_scope(&role, scope_type, scope_id)?;

        let assignment = self.store
            .assign_role(user_id, role_id, scope_type, scope_id, assigned_by)
            .await?;

        info_!(user_id = %user_id, role_id = %role_id, assignment_id = %assignment.id, "Role assigned successfully");
        Ok(assignment)
    }

    /// Revoke a role assignment.
    pub async fn revoke_role(&self, assignment_id: &str) -> Result<(), RbacError> {
        debug_!(assignment_id = %assignment_id, "Revoking role assignment");
        self.store.revoke_role(assignment_id).await?;
        info_!(assignment_id = %assignment_id, "Role assignment revoked");
        Ok(())
    }

    /// Get all role assignments for a user.
    pub async fn get_user_roles(
        &self,
        user_id: &str,
        org_id: Option<&str>,
    ) -> Result<Vec<RoleAssignment>, RbacError> {
        self.store.get_user_roles(user_id, org_id).await
    }

    /// Check if user has a specific permission.
    pub async fn has_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError> {
        self.store.has_permission(user_id, org_id, permission).await
    }

    /// Require a permission, returning an error if not granted.
    pub async fn require_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<(), RbacError> {
        if !self.has_permission(user_id, org_id, permission).await? {
            warn_!(user_id = %user_id, permission = %permission, org_id = ?org_id, "Permission denied");
            return Err(RbacError::PermissionDenied {
                user_id: user_id.to_string(),
                permission: permission.to_string(),
                resource: org_id.map(|s| s.to_string()),
            });
        }
        Ok(())
    }

    // ========================================================
    // Custom Role CRUD (P2)
    // ========================================================

    /// Create a custom role.
    pub async fn create_role(&self, input: CreateRoleInput) -> Result<Role, RbacError> {
        debug_!(name = %input.name, org_id = ?input.organization_id, "Creating custom role");
        let role = self.store.create_role(input).await?;
        info_!(role_id = %role.id, name = %role.name, "Custom role created");
        Ok(role)
    }

    /// Update a custom role.
    pub async fn update_role(
        &self,
        role_id: &str,
        input: UpdateRoleInput,
    ) -> Result<Role, RbacError> {
        debug_!(role_id = %role_id, "Updating custom role");
        let role = self.store.update_role(role_id, input).await?;
        info_!(role_id = %role_id, "Custom role updated");
        Ok(role)
    }

    /// Delete a custom role.
    pub async fn delete_role(&self, role_id: &str) -> Result<(), RbacError> {
        debug_!(role_id = %role_id, "Deleting custom role");
        self.store.delete_role(role_id).await?;
        info_!(role_id = %role_id, "Custom role deleted");
        Ok(())
    }

    /// Add a permission to a role.
    pub async fn add_permission_to_role(
        &self,
        role_id: &str,
        permission_name: &str,
    ) -> Result<(), RbacError> {
        debug_!(role_id = %role_id, permission = %permission_name, "Adding permission to role");

        let perm = self
            .store
            .get_permission_by_name(permission_name)
            .await?
            .ok_or_else(|| {
                warn_!(permission = %permission_name, "Permission not found");
                RbacError::PermissionNotFound(permission_name.to_string())
            })?;

        self.store.add_permission_to_role(role_id, &perm.id).await?;
        info_!(role_id = %role_id, permission = %permission_name, "Permission added to role");
        Ok(())
    }

    /// Remove a permission from a role.
    pub async fn remove_permission_from_role(
        &self,
        role_id: &str,
        permission_name: &str,
    ) -> Result<(), RbacError> {
        debug_!(role_id = %role_id, permission = %permission_name, "Removing permission from role");

        let perm = self
            .store
            .get_permission_by_name(permission_name)
            .await?
            .ok_or_else(|| {
                warn_!(permission = %permission_name, "Permission not found");
                RbacError::PermissionNotFound(permission_name.to_string())
            })?;

        self.store
            .remove_permission_from_role(role_id, &perm.id)
            .await?;
        info_!(role_id = %role_id, permission = %permission_name, "Permission removed from role");
        Ok(())
    }

    // ========================================================
    // Permission Inheritance (P2)
    // ========================================================

    /// Check if user has permission with inheritance.
    /// For project scope, also checks organization-level permissions.
    pub async fn has_permission_with_inheritance(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        project_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError> {
        self.store
            .has_permission_with_inheritance(user_id, org_id, project_id, permission)
            .await
    }

    /// Require a permission with inheritance, returning an error if not granted.
    pub async fn require_permission_with_inheritance(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        project_id: Option<&str>,
        permission: &str,
    ) -> Result<(), RbacError> {
        if !self
            .has_permission_with_inheritance(user_id, org_id, project_id, permission)
            .await?
        {
            warn_!(user_id = %user_id, permission = %permission, org_id = ?org_id, project_id = ?project_id, "Permission denied (with inheritance check)");
            return Err(RbacError::PermissionDenied {
                user_id: user_id.to_string(),
                permission: permission.to_string(),
                resource: project_id.or(org_id).map(|s| s.to_string()),
            });
        }
        Ok(())
    }

    // ========================================================
    // Internal Helpers
    // ========================================================

    fn validate_scope(
        &self,
        role: &Role,
        scope_type: &str,
        scope_id: Option<&str>,
    ) -> Result<(), RbacError> {
        match scope_type {
            scope_types::SYSTEM => {
                if scope_id.is_some() {
                    return Err(RbacError::InvalidScope {
                        scope_type: scope_type.to_string(),
                        scope_id: scope_id.unwrap_or_default().to_string(),
                    });
                }
            }
            scope_types::ORGANIZATION | scope_types::PROJECT => {
                if scope_id.is_none() {
                    return Err(RbacError::InvalidScope {
                        scope_type: scope_type.to_string(),
                        scope_id: "missing".to_string(),
                    });
                }
                if let Some(role_org_id) = &role.organization_id {
                    if scope_type == scope_types::ORGANIZATION
                        && scope_id != Some(role_org_id.as_str())
                    {
                        return Err(RbacError::InvalidScope {
                            scope_type: scope_type.to_string(),
                            scope_id: scope_id.unwrap_or_default().to_string(),
                        });
                    }
                }
            }
            _ => {
                return Err(RbacError::InvalidScope {
                    scope_type: scope_type.to_string(),
                    scope_id: scope_id.unwrap_or_default().to_string(),
                });
            }
        }
        Ok(())
    }
}

// ============================================================
// PermissionChecker Implementation
// ============================================================

#[async_trait]
impl<S: RoleStore + 'static> PermissionChecker for RbacService<S> {
    async fn check(
        &self,
        ctx: &PermissionContext,
        permission: &str,
    ) -> Result<PermissionResult, RbacError> {
        let assignments = self
            .store
            .get_user_roles(&ctx.user_id, ctx.organization_id.as_deref())
            .await?;

        for assignment in &assignments {
            let role_perms = self.store.get_role_permissions(&assignment.role_id).await?;

            for perm in &role_perms {
                if perm.name == permission {
                    let role = self.store.get_role_by_id(&assignment.role_id).await?;
                    let granted_by = role
                        .map(|r| r.display_name.unwrap_or(r.name))
                        .unwrap_or_else(|| assignment.role_id.clone());

                    return Ok(PermissionResult::allowed(granted_by));
                }
            }
        }

        // Check built-in role permissions as fallback
        for assignment in &assignments {
            if let Some(role) = self.store.get_role_by_id(&assignment.role_id).await? {
                if role.is_builtin() {
                    if let Ok(role_type) = role.name.parse::<RoleType>() {
                        let default_perms = default_permissions_for_role(role_type);
                        if default_perms.contains(permission) {
                            let granted_by = role.display_name.unwrap_or(role.name);
                            return Ok(PermissionResult::allowed(granted_by));
                        }
                    }
                }
            }
        }

        Ok(PermissionResult::denied(format!(
            "permission '{}' not granted to user '{}'",
            permission, ctx.user_id
        )))
    }

    async fn get_permissions(&self, ctx: &PermissionContext) -> Result<HashSet<String>, RbacError> {
        let mut permissions = HashSet::new();

        let assignments = self
            .store
            .get_user_roles(&ctx.user_id, ctx.organization_id.as_deref())
            .await?;

        for assignment in assignments {
            let role_perms = self.store.get_role_permissions(&assignment.role_id).await?;
            for perm in role_perms {
                permissions.insert(perm.name);
            }

            if let Some(role) = self.store.get_role_by_id(&assignment.role_id).await? {
                if role.is_builtin() {
                    if let Ok(role_type) = role.name.parse::<RoleType>() {
                        let default_perms = default_permissions_for_role(role_type);
                        for perm in default_perms {
                            permissions.insert(perm.to_string());
                        }
                    }
                }
            }
        }

        Ok(permissions)
    }

    async fn get_roles(&self, ctx: &PermissionContext) -> Result<Vec<Role>, RbacError> {
        let assignments = self
            .store
            .get_user_roles(&ctx.user_id, ctx.organization_id.as_deref())
            .await?;

        let mut roles = Vec::new();
        for assignment in assignments {
            if let Some(role) = self.store.get_role_by_id(&assignment.role_id).await? {
                roles.push(role);
            }
        }

        Ok(roles)
    }
}

/// Shared RBAC service handle.
pub type SharedRbacService<S> = Arc<RbacService<S>>;
