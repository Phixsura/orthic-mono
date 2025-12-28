//! Role-Based Access Control (RBAC) for orthic-user.
//!
//! This module provides permission checking for Dashboard operations.
//! It does NOT control API Key runtime permissions - those are stored
//! directly on the API Key and checked by airlock-gateway.
//!
//! # Built-in Roles
//!
//! - `super_admin`: Platform-wide all permissions
//! - `owner`: Organization owner, all permissions within org
//! - `admin`: Organization admin, management permissions
//! - `member`: Standard user, basic usage permissions
//! - `viewer`: Read-only access

mod cache;
mod handlers;
mod rls;
mod service;

pub use cache::{CacheStats, CachedRbacService, PermissionCacheConfig};
pub use handlers::{
    AddPermissionRequest, AddPermissionResponse, AssignRoleRequest, AssignRoleResponse,
    CheckPermissionInheritanceRequest, CheckPermissionRequest, CheckPermissionResponse,
    CreateRoleRequest, CreateRoleResponse, DeleteRoleRequest, DeleteRoleResponse, GetRoleRequest,
    GetRoleResponse, GetUserRolesRequest, GetUserRolesResponse, ListRolesRequest,
    ListRolesResponse, PermissionInfo, RbacHandler, RemovePermissionRequest,
    RemovePermissionResponse, RevokeRoleRequest, RevokeRoleResponse, RoleAssignmentInfo, RoleInfo,
    UpdateRoleRequest, UpdateRoleResponse,
};
pub use rls::{
    check_is_super_admin, check_org_access, get_rls_info, with_rls_context, RlsContext,
    RlsPolicyInfo,
};
pub use service::{RbacService, SharedRbacService};

#[cfg(feature = "redis")]
pub use cache::redis_invalidation;

use async_trait::async_trait;
use std::collections::HashSet;
use std::str::FromStr;
use std::sync::Arc;

use crate::error::RbacError;
use crate::types::{Permission, Role, RoleAssignment};

// ============================================================
// Built-in Roles
// ============================================================

/// Built-in role type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleType {
    /// Platform super admin.
    SuperAdmin,
    /// Organization owner.
    Owner,
    /// Organization admin.
    Admin,
    /// Standard member.
    Member,
    /// Read-only viewer.
    Viewer,
    /// Custom role.
    Custom,
}

impl RoleType {
    pub fn as_str(&self) -> &'static str {
        match self {
            RoleType::SuperAdmin => "super_admin",
            RoleType::Owner => "owner",
            RoleType::Admin => "admin",
            RoleType::Member => "member",
            RoleType::Viewer => "viewer",
            RoleType::Custom => "custom",
        }
    }

    /// Check if this is a built-in role.
    pub fn is_builtin(&self) -> bool {
        !matches!(self, RoleType::Custom)
    }
}

impl FromStr for RoleType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "super_admin" => Ok(RoleType::SuperAdmin),
            "owner" => Ok(RoleType::Owner),
            "admin" => Ok(RoleType::Admin),
            "member" => Ok(RoleType::Member),
            "viewer" => Ok(RoleType::Viewer),
            "custom" => Ok(RoleType::Custom),
            _ => Err(()),
        }
    }
}

// ============================================================
// Permissions
// ============================================================

/// Well-known permission names.
pub mod permissions {
    // User management
    pub const USER_CREATE: &str = "user.create";
    pub const USER_READ: &str = "user.read";
    pub const USER_UPDATE: &str = "user.update";
    pub const USER_DELETE: &str = "user.delete";

    // Endpoint management
    pub const ENDPOINT_CREATE: &str = "endpoint.create";
    pub const ENDPOINT_READ: &str = "endpoint.read";
    pub const ENDPOINT_UPDATE: &str = "endpoint.update";
    pub const ENDPOINT_DELETE: &str = "endpoint.delete";
    pub const ENDPOINT_USE: &str = "endpoint.use";

    // API Key management
    pub const API_KEY_CREATE: &str = "api_key.create";
    pub const API_KEY_READ: &str = "api_key.read";
    pub const API_KEY_DELETE: &str = "api_key.delete";

    // Provider management
    pub const PROVIDER_CREATE: &str = "provider.create";
    pub const PROVIDER_READ: &str = "provider.read";
    pub const PROVIDER_UPDATE: &str = "provider.update";
    pub const PROVIDER_DELETE: &str = "provider.delete";

    // Team/Project management
    pub const TEAM_MANAGE: &str = "team.manage";

    // Role management
    pub const ROLE_MANAGE: &str = "role.manage";

    // SSO management
    pub const SSO_MANAGE: &str = "sso.manage";

    // Audit
    pub const AUDIT_READ: &str = "audit.read";

    // Billing
    pub const BILLING_READ: &str = "billing.read";
    pub const BILLING_MANAGE: &str = "billing.manage";

    // Settings
    pub const SETTINGS_READ: &str = "settings.read";
    pub const SETTINGS_UPDATE: &str = "settings.update";
}

// ============================================================
// Scope Types
// ============================================================

/// Well-known scope type names for role assignments.
pub mod scope_types {
    /// System-wide scope (no scope_id required).
    pub const SYSTEM: &str = "system";

    /// Organization scope (requires org_id).
    pub const ORGANIZATION: &str = "organization";

    /// Project scope (requires project_id).
    pub const PROJECT: &str = "project";

    /// Resource-level scope (requires resource_id).
    pub const RESOURCE: &str = "resource";
}

// ============================================================
// PermissionChecker
// ============================================================

/// Context for permission checks.
#[derive(Debug, Clone)]
pub struct PermissionContext {
    /// User performing the action.
    pub user_id: String,

    /// Current organization context.
    pub organization_id: Option<String>,

    /// Resource ID being accessed (optional).
    pub resource_id: Option<String>,

    /// Resource type being accessed (optional).
    pub resource_type: Option<String>,
}

impl PermissionContext {
    pub fn new(user_id: impl Into<String>) -> Self {
        Self {
            user_id: user_id.into(),
            organization_id: None,
            resource_id: None,
            resource_type: None,
        }
    }

    pub fn with_org(mut self, org_id: impl Into<String>) -> Self {
        self.organization_id = Some(org_id.into());
        self
    }

    pub fn with_resource(
        mut self,
        resource_type: impl Into<String>,
        resource_id: impl Into<String>,
    ) -> Self {
        self.resource_type = Some(resource_type.into());
        self.resource_id = Some(resource_id.into());
        self
    }
}

/// Result of a permission check.
#[derive(Debug, Clone)]
pub struct PermissionResult {
    /// Whether the permission is granted.
    pub allowed: bool,

    /// Reason for denial (if denied).
    pub reason: Option<String>,

    /// Which role granted the permission (if allowed).
    pub granted_by: Option<String>,
}

impl PermissionResult {
    pub fn allowed(granted_by: impl Into<String>) -> Self {
        Self {
            allowed: true,
            reason: None,
            granted_by: Some(granted_by.into()),
        }
    }

    pub fn denied(reason: impl Into<String>) -> Self {
        Self {
            allowed: false,
            reason: Some(reason.into()),
            granted_by: None,
        }
    }
}

/// Permission checker trait.
#[async_trait]
pub trait PermissionChecker: Send + Sync {
    /// Check if user has a specific permission.
    async fn check(
        &self,
        ctx: &PermissionContext,
        permission: &str,
    ) -> Result<PermissionResult, RbacError>;

    /// Check multiple permissions (all must be granted).
    async fn check_all(
        &self,
        ctx: &PermissionContext,
        permissions: &[&str],
    ) -> Result<PermissionResult, RbacError> {
        for perm in permissions {
            let result = self.check(ctx, perm).await?;
            if !result.allowed {
                return Ok(result);
            }
        }
        Ok(PermissionResult::allowed("all"))
    }

    /// Check multiple permissions (any must be granted).
    async fn check_any(
        &self,
        ctx: &PermissionContext,
        permissions: &[&str],
    ) -> Result<PermissionResult, RbacError> {
        for perm in permissions {
            let result = self.check(ctx, perm).await?;
            if result.allowed {
                return Ok(result);
            }
        }
        Ok(PermissionResult::denied(
            "none of the required permissions granted",
        ))
    }

    /// Get all permissions for a user in a context.
    async fn get_permissions(&self, ctx: &PermissionContext) -> Result<HashSet<String>, RbacError>;

    /// Get all roles for a user in a context.
    async fn get_roles(&self, ctx: &PermissionContext) -> Result<Vec<Role>, RbacError>;
}

/// Shared permission checker handle.
pub type SharedPermissionChecker = Arc<dyn PermissionChecker>;

// ============================================================
// RoleStore
// ============================================================

/// Input for creating a custom role.
#[derive(Debug, Clone)]
pub struct CreateRoleInput {
    /// Organization ID (None for system-wide role, requires super_admin).
    pub organization_id: Option<String>,
    /// Role name (must be unique within org scope).
    pub name: String,
    /// Display name.
    pub display_name: Option<String>,
    /// Description.
    pub description: Option<String>,
}

/// Input for updating a custom role.
#[derive(Debug, Clone, Default)]
pub struct UpdateRoleInput {
    /// New display name.
    pub display_name: Option<String>,
    /// New description.
    pub description: Option<String>,
    /// Enable or disable the role.
    pub is_enabled: Option<bool>,
}

/// Role storage trait.
#[async_trait]
pub trait RoleStore: Send + Sync {
    /// Get a role by ID.
    async fn get_role_by_id(&self, id: &str) -> Result<Option<Role>, RbacError>;

    /// Get a role by name within an organization.
    async fn get_role_by_name(
        &self,
        org_id: Option<&str>,
        name: &str,
    ) -> Result<Option<Role>, RbacError>;

    /// List all roles for an organization (including system roles).
    async fn list_roles(&self, org_id: Option<&str>) -> Result<Vec<Role>, RbacError>;

    /// Get permissions for a role.
    async fn get_role_permissions(&self, role_id: &str) -> Result<Vec<Permission>, RbacError>;

    /// Get role assignments for a user.
    async fn get_user_roles(
        &self,
        user_id: &str,
        org_id: Option<&str>,
    ) -> Result<Vec<RoleAssignment>, RbacError>;

    /// Assign a role to a user.
    async fn assign_role(
        &self,
        user_id: &str,
        role_id: &str,
        scope_type: &str,
        scope_id: Option<&str>,
        assigned_by: Option<&str>,
    ) -> Result<RoleAssignment, RbacError>;

    /// Revoke a role from a user.
    async fn revoke_role(&self, assignment_id: &str) -> Result<(), RbacError>;

    /// Check if user has a specific permission.
    async fn has_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError>;

    // ========================================================
    // Custom Role CRUD (P2)
    // ========================================================

    /// Create a custom role.
    async fn create_role(&self, input: CreateRoleInput) -> Result<Role, RbacError>;

    /// Update a custom role.
    async fn update_role(&self, role_id: &str, input: UpdateRoleInput) -> Result<Role, RbacError>;

    /// Delete a custom role.
    async fn delete_role(&self, role_id: &str) -> Result<(), RbacError>;

    /// Add a permission to a role.
    async fn add_permission_to_role(
        &self,
        role_id: &str,
        permission_id: &str,
    ) -> Result<(), RbacError>;

    /// Remove a permission from a role.
    async fn remove_permission_from_role(
        &self,
        role_id: &str,
        permission_id: &str,
    ) -> Result<(), RbacError>;

    /// Get permission by name.
    async fn get_permission_by_name(&self, name: &str) -> Result<Option<Permission>, RbacError>;

    // ========================================================
    // Permission Inheritance (P2)
    // ========================================================

    /// Check if user has permission with inheritance.
    /// For project scope, also checks organization-level permissions.
    async fn has_permission_with_inheritance(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        project_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError>;
}

// ============================================================
// Default Permission Sets
// ============================================================

/// Get default permissions for a built-in role.
pub fn default_permissions_for_role(role: RoleType) -> HashSet<&'static str> {
    let mut perms = HashSet::new();

    match role {
        RoleType::SuperAdmin => {
            // All permissions
            perms.insert(permissions::USER_CREATE);
            perms.insert(permissions::USER_READ);
            perms.insert(permissions::USER_UPDATE);
            perms.insert(permissions::USER_DELETE);
            perms.insert(permissions::ENDPOINT_CREATE);
            perms.insert(permissions::ENDPOINT_READ);
            perms.insert(permissions::ENDPOINT_UPDATE);
            perms.insert(permissions::ENDPOINT_DELETE);
            perms.insert(permissions::ENDPOINT_USE);
            perms.insert(permissions::API_KEY_CREATE);
            perms.insert(permissions::API_KEY_READ);
            perms.insert(permissions::API_KEY_DELETE);
            perms.insert(permissions::PROVIDER_CREATE);
            perms.insert(permissions::PROVIDER_READ);
            perms.insert(permissions::PROVIDER_UPDATE);
            perms.insert(permissions::PROVIDER_DELETE);
            perms.insert(permissions::TEAM_MANAGE);
            perms.insert(permissions::ROLE_MANAGE);
            perms.insert(permissions::SSO_MANAGE);
            perms.insert(permissions::AUDIT_READ);
            perms.insert(permissions::BILLING_READ);
            perms.insert(permissions::BILLING_MANAGE);
            perms.insert(permissions::SETTINGS_READ);
            perms.insert(permissions::SETTINGS_UPDATE);
        }
        RoleType::Owner => {
            // All except SSO management
            perms.insert(permissions::USER_CREATE);
            perms.insert(permissions::USER_READ);
            perms.insert(permissions::USER_UPDATE);
            perms.insert(permissions::USER_DELETE);
            perms.insert(permissions::ENDPOINT_CREATE);
            perms.insert(permissions::ENDPOINT_READ);
            perms.insert(permissions::ENDPOINT_UPDATE);
            perms.insert(permissions::ENDPOINT_DELETE);
            perms.insert(permissions::ENDPOINT_USE);
            perms.insert(permissions::API_KEY_CREATE);
            perms.insert(permissions::API_KEY_READ);
            perms.insert(permissions::API_KEY_DELETE);
            perms.insert(permissions::PROVIDER_CREATE);
            perms.insert(permissions::PROVIDER_READ);
            perms.insert(permissions::PROVIDER_UPDATE);
            perms.insert(permissions::PROVIDER_DELETE);
            perms.insert(permissions::TEAM_MANAGE);
            perms.insert(permissions::ROLE_MANAGE);
            perms.insert(permissions::AUDIT_READ);
            perms.insert(permissions::BILLING_READ);
            perms.insert(permissions::BILLING_MANAGE);
            perms.insert(permissions::SETTINGS_READ);
            perms.insert(permissions::SETTINGS_UPDATE);
        }
        RoleType::Admin => {
            perms.insert(permissions::USER_CREATE);
            perms.insert(permissions::USER_READ);
            perms.insert(permissions::USER_UPDATE);
            perms.insert(permissions::ENDPOINT_CREATE);
            perms.insert(permissions::ENDPOINT_READ);
            perms.insert(permissions::ENDPOINT_UPDATE);
            perms.insert(permissions::ENDPOINT_DELETE);
            perms.insert(permissions::API_KEY_CREATE);
            perms.insert(permissions::API_KEY_READ);
            perms.insert(permissions::API_KEY_DELETE);
            perms.insert(permissions::PROVIDER_READ);
            perms.insert(permissions::TEAM_MANAGE);
            perms.insert(permissions::AUDIT_READ);
            perms.insert(permissions::SETTINGS_READ);
        }
        RoleType::Member => {
            perms.insert(permissions::USER_READ);
            perms.insert(permissions::ENDPOINT_READ);
            perms.insert(permissions::ENDPOINT_USE);
            perms.insert(permissions::API_KEY_CREATE);
            perms.insert(permissions::API_KEY_READ);
            perms.insert(permissions::PROVIDER_READ);
        }
        RoleType::Viewer => {
            perms.insert(permissions::USER_READ);
            perms.insert(permissions::ENDPOINT_READ);
            perms.insert(permissions::PROVIDER_READ);
            perms.insert(permissions::BILLING_READ);
        }
        RoleType::Custom => {
            // Custom roles have no default permissions
        }
    }

    perms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_role_type_conversion() {
        assert_eq!(RoleType::Admin.as_str(), "admin");
        assert_eq!("owner".parse::<RoleType>().ok(), Some(RoleType::Owner));
        assert!(RoleType::SuperAdmin.is_builtin());
        assert!(!RoleType::Custom.is_builtin());
    }

    #[test]
    fn test_default_permissions() {
        let admin_perms = default_permissions_for_role(RoleType::Admin);
        assert!(admin_perms.contains(permissions::USER_CREATE));
        assert!(!admin_perms.contains(permissions::SSO_MANAGE));

        let viewer_perms = default_permissions_for_role(RoleType::Viewer);
        assert!(viewer_perms.contains(permissions::USER_READ));
        assert!(!viewer_perms.contains(permissions::USER_CREATE));
    }

    #[test]
    fn test_permission_context() {
        let ctx = PermissionContext::new("usr_123")
            .with_org("org_456")
            .with_resource("endpoint", "ep_789");

        assert_eq!(ctx.user_id, "usr_123");
        assert_eq!(ctx.organization_id, Some("org_456".into()));
        assert_eq!(ctx.resource_type, Some("endpoint".into()));
        assert_eq!(ctx.resource_id, Some("ep_789".into()));
    }

    #[test]
    fn test_permission_result() {
        let allowed = PermissionResult::allowed("admin");
        assert!(allowed.allowed);
        assert_eq!(allowed.granted_by, Some("admin".into()));

        let denied = PermissionResult::denied("insufficient permissions");
        assert!(!denied.allowed);
        assert!(denied.reason.is_some());
    }

    #[test]
    fn test_super_admin_has_all_permissions() {
        let perms = default_permissions_for_role(RoleType::SuperAdmin);

        // Should have all permissions
        assert!(perms.contains(permissions::USER_CREATE));
        assert!(perms.contains(permissions::ENDPOINT_CREATE));
        assert!(perms.contains(permissions::API_KEY_CREATE));
        assert!(perms.contains(permissions::PROVIDER_CREATE));
        assert!(perms.contains(permissions::TEAM_MANAGE));
        assert!(perms.contains(permissions::ROLE_MANAGE));
        assert!(perms.contains(permissions::SSO_MANAGE));
        assert!(perms.contains(permissions::AUDIT_READ));
        assert!(perms.contains(permissions::BILLING_MANAGE));
        assert!(perms.contains(permissions::SETTINGS_UPDATE));
    }

    #[test]
    fn test_owner_permissions() {
        let perms = default_permissions_for_role(RoleType::Owner);

        // Owner has most permissions except SSO management
        assert!(perms.contains(permissions::USER_DELETE));
        assert!(perms.contains(permissions::BILLING_MANAGE));
        assert!(perms.contains(permissions::ROLE_MANAGE));
        assert!(!perms.contains(permissions::SSO_MANAGE)); // Owner cannot manage SSO
    }

    #[test]
    fn test_admin_permissions() {
        let perms = default_permissions_for_role(RoleType::Admin);

        // Admin can manage users and endpoints
        assert!(perms.contains(permissions::USER_CREATE));
        assert!(perms.contains(permissions::ENDPOINT_DELETE));
        assert!(perms.contains(permissions::API_KEY_CREATE));

        // But cannot delete users or manage billing
        assert!(!perms.contains(permissions::USER_DELETE));
        assert!(!perms.contains(permissions::BILLING_MANAGE));
        assert!(!perms.contains(permissions::ROLE_MANAGE));
    }

    #[test]
    fn test_member_permissions() {
        let perms = default_permissions_for_role(RoleType::Member);

        // Member can read and use endpoints
        assert!(perms.contains(permissions::USER_READ));
        assert!(perms.contains(permissions::ENDPOINT_READ));
        assert!(perms.contains(permissions::ENDPOINT_USE));
        assert!(perms.contains(permissions::API_KEY_CREATE));

        // But cannot create/update endpoints or manage teams
        assert!(!perms.contains(permissions::ENDPOINT_CREATE));
        assert!(!perms.contains(permissions::TEAM_MANAGE));
        assert!(!perms.contains(permissions::USER_CREATE));
    }

    #[test]
    fn test_viewer_permissions() {
        let perms = default_permissions_for_role(RoleType::Viewer);

        // Viewer only has read permissions
        assert!(perms.contains(permissions::USER_READ));
        assert!(perms.contains(permissions::ENDPOINT_READ));
        assert!(perms.contains(permissions::PROVIDER_READ));
        assert!(perms.contains(permissions::BILLING_READ));

        // Cannot modify anything
        assert!(!perms.contains(permissions::USER_CREATE));
        assert!(!perms.contains(permissions::ENDPOINT_CREATE));
        assert!(!perms.contains(permissions::API_KEY_CREATE));
    }

    #[test]
    fn test_custom_role_has_no_default_permissions() {
        let perms = default_permissions_for_role(RoleType::Custom);
        assert!(perms.is_empty());
    }

    #[test]
    fn test_role_type_all_variants() {
        assert_eq!(RoleType::SuperAdmin.as_str(), "super_admin");
        assert_eq!(RoleType::Owner.as_str(), "owner");
        assert_eq!(RoleType::Admin.as_str(), "admin");
        assert_eq!(RoleType::Member.as_str(), "member");
        assert_eq!(RoleType::Viewer.as_str(), "viewer");
        assert_eq!(RoleType::Custom.as_str(), "custom");
    }

    #[test]
    fn test_role_type_from_str_all_variants() {
        assert_eq!(
            "super_admin".parse::<RoleType>().ok(),
            Some(RoleType::SuperAdmin)
        );
        assert_eq!("owner".parse::<RoleType>().ok(), Some(RoleType::Owner));
        assert_eq!("admin".parse::<RoleType>().ok(), Some(RoleType::Admin));
        assert_eq!("member".parse::<RoleType>().ok(), Some(RoleType::Member));
        assert_eq!("viewer".parse::<RoleType>().ok(), Some(RoleType::Viewer));
        assert_eq!("custom".parse::<RoleType>().ok(), Some(RoleType::Custom));
        assert_eq!("invalid".parse::<RoleType>().ok(), None);
    }

    #[test]
    fn test_all_builtin_roles_are_builtin() {
        assert!(RoleType::SuperAdmin.is_builtin());
        assert!(RoleType::Owner.is_builtin());
        assert!(RoleType::Admin.is_builtin());
        assert!(RoleType::Member.is_builtin());
        assert!(RoleType::Viewer.is_builtin());
        assert!(!RoleType::Custom.is_builtin());
    }

    #[test]
    fn test_permission_context_builder_pattern() {
        let ctx1 = PermissionContext::new("usr_123");
        assert_eq!(ctx1.user_id, "usr_123");
        assert!(ctx1.organization_id.is_none());
        assert!(ctx1.resource_id.is_none());

        let ctx2 = PermissionContext::new("usr_456").with_org("org_789");
        assert_eq!(ctx2.user_id, "usr_456");
        assert_eq!(ctx2.organization_id, Some("org_789".into()));

        let ctx3 = PermissionContext::new("usr_999")
            .with_org("org_111")
            .with_resource("api_key", "key_222");
        assert_eq!(ctx3.user_id, "usr_999");
        assert_eq!(ctx3.organization_id, Some("org_111".into()));
        assert_eq!(ctx3.resource_type, Some("api_key".into()));
        assert_eq!(ctx3.resource_id, Some("key_222".into()));
    }

    #[test]
    fn test_permission_result_construction() {
        let allowed = PermissionResult::allowed("role_admin");
        assert!(allowed.allowed);
        assert!(allowed.reason.is_none());
        assert_eq!(allowed.granted_by, Some("role_admin".into()));

        let denied = PermissionResult::denied("user not member of organization");
        assert!(!denied.allowed);
        assert_eq!(
            denied.reason,
            Some("user not member of organization".into())
        );
        assert!(denied.granted_by.is_none());
    }

    #[test]
    fn test_role_hierarchy() {
        let super_admin = default_permissions_for_role(RoleType::SuperAdmin);
        let owner = default_permissions_for_role(RoleType::Owner);
        let admin = default_permissions_for_role(RoleType::Admin);
        let member = default_permissions_for_role(RoleType::Member);
        let viewer = default_permissions_for_role(RoleType::Viewer);

        // SuperAdmin should have more permissions than Owner
        assert!(super_admin.len() > owner.len());

        // Owner should have more permissions than Admin
        assert!(owner.len() > admin.len());

        // Admin should have more permissions than Member
        assert!(admin.len() > member.len());

        // Member should have more permissions than Viewer
        assert!(member.len() > viewer.len());
    }

    #[test]
    fn test_endpoint_permissions_complete_set() {
        let super_admin = default_permissions_for_role(RoleType::SuperAdmin);

        // SuperAdmin should have all endpoint permissions
        assert!(super_admin.contains(permissions::ENDPOINT_CREATE));
        assert!(super_admin.contains(permissions::ENDPOINT_READ));
        assert!(super_admin.contains(permissions::ENDPOINT_UPDATE));
        assert!(super_admin.contains(permissions::ENDPOINT_DELETE));
        assert!(super_admin.contains(permissions::ENDPOINT_USE));
    }

    #[test]
    fn test_billing_permissions_restricted() {
        let admin = default_permissions_for_role(RoleType::Admin);
        let member = default_permissions_for_role(RoleType::Member);
        let viewer = default_permissions_for_role(RoleType::Viewer);

        // Only viewer can read billing (but not manage)
        assert!(!admin.contains(permissions::BILLING_READ));
        assert!(!member.contains(permissions::BILLING_READ));
        assert!(viewer.contains(permissions::BILLING_READ));

        // None can manage billing
        assert!(!admin.contains(permissions::BILLING_MANAGE));
        assert!(!member.contains(permissions::BILLING_MANAGE));
        assert!(!viewer.contains(permissions::BILLING_MANAGE));
    }
}
