//! RBAC integration tests.

use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use orthic_user::error::RbacError;
use orthic_user::rbac::{
    permissions, scope_types, CreateRoleInput, PermissionChecker, PermissionContext, RbacHandler,
    RbacService, RoleStore, RoleType, UpdateRoleInput,
};
use orthic_user::types::{Permission, Role, RoleAssignment};

// ============================================================
// Mock RoleStore
// ============================================================

#[derive(Clone)]
struct MockRoleStore {
    roles: Arc<Mutex<HashMap<String, Role>>>,
    permissions: Arc<Mutex<HashMap<String, Vec<Permission>>>>,
    assignments: Arc<Mutex<Vec<RoleAssignment>>>,
}

impl MockRoleStore {
    fn new() -> Self {
        Self {
            roles: Arc::new(Mutex::new(HashMap::new())),
            permissions: Arc::new(Mutex::new(HashMap::new())),
            assignments: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn add_role(&self, role: Role) {
        self.roles.lock().unwrap().insert(role.id.clone(), role);
    }

    fn set_role_permissions(&self, role_id: &str, perms: Vec<Permission>) {
        self.permissions
            .lock()
            .unwrap()
            .insert(role_id.to_string(), perms);
    }

    fn add_assignment(&self, assignment: RoleAssignment) {
        self.assignments.lock().unwrap().push(assignment);
    }
}

#[async_trait]
impl RoleStore for MockRoleStore {
    async fn get_role_by_id(&self, id: &str) -> Result<Option<Role>, RbacError> {
        Ok(self.roles.lock().unwrap().get(id).cloned())
    }

    async fn get_role_by_name(
        &self,
        _org_id: Option<&str>,
        name: &str,
    ) -> Result<Option<Role>, RbacError> {
        Ok(self
            .roles
            .lock()
            .unwrap()
            .values()
            .find(|r| r.name == name)
            .cloned())
    }

    async fn list_roles(&self, _org_id: Option<&str>) -> Result<Vec<Role>, RbacError> {
        Ok(self.roles.lock().unwrap().values().cloned().collect())
    }

    async fn get_role_permissions(&self, role_id: &str) -> Result<Vec<Permission>, RbacError> {
        Ok(self
            .permissions
            .lock()
            .unwrap()
            .get(role_id)
            .cloned()
            .unwrap_or_default())
    }

    async fn get_user_roles(
        &self,
        user_id: &str,
        _org_id: Option<&str>,
    ) -> Result<Vec<RoleAssignment>, RbacError> {
        Ok(self
            .assignments
            .lock()
            .unwrap()
            .iter()
            .filter(|a| a.user_id == user_id && a.is_active)
            .cloned()
            .collect())
    }

    async fn assign_role(
        &self,
        user_id: &str,
        role_id: &str,
        scope_type: &str,
        scope_id: Option<&str>,
        assigned_by: Option<&str>,
    ) -> Result<RoleAssignment, RbacError> {
        let now = Utc::now();
        let assignment = RoleAssignment {
            id: format!("ra_{}", uuid::Uuid::new_v4()),
            user_id: user_id.to_string(),
            role_id: role_id.to_string(),
            scope_type: scope_type.to_string(),
            scope_id: scope_id.map(|s| s.to_string()),
            assigned_by: assigned_by.map(|s| s.to_string()),
            valid_from: now,
            valid_until: None,
            is_active: true,
            created_at: now,
        };
        self.assignments.lock().unwrap().push(assignment.clone());
        Ok(assignment)
    }

    async fn revoke_role(&self, assignment_id: &str) -> Result<(), RbacError> {
        let mut assignments = self.assignments.lock().unwrap();
        if let Some(a) = assignments.iter_mut().find(|a| a.id == assignment_id) {
            a.is_active = false;
            Ok(())
        } else {
            Err(RbacError::RoleNotFound(assignment_id.to_string()))
        }
    }

    async fn has_permission(
        &self,
        user_id: &str,
        _org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError> {
        let assignments = self.assignments.lock().unwrap();
        let perms = self.permissions.lock().unwrap();

        for assignment in assignments
            .iter()
            .filter(|a| a.user_id == user_id && a.is_active)
        {
            if let Some(role_perms) = perms.get(&assignment.role_id) {
                if role_perms.iter().any(|p| p.name == permission) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    // ========================================================
    // P2: Custom Role CRUD
    // ========================================================

    async fn create_role(&self, input: CreateRoleInput) -> Result<Role, RbacError> {
        // Check for duplicate
        if self
            .roles
            .lock()
            .unwrap()
            .values()
            .any(|r| r.name == input.name && r.organization_id == input.organization_id)
        {
            return Err(RbacError::RoleDuplicate {
                name: input.name,
                org_id: input.organization_id,
            });
        }

        let now = Utc::now();
        let role = Role {
            id: format!("role_{}", uuid::Uuid::new_v4()),
            organization_id: input.organization_id,
            name: input.name,
            display_name: input.display_name,
            description: input.description,
            role_type: "custom".to_string(),
            is_enabled: true,
            created_at: now,
            updated_at: now,
        };

        self.roles
            .lock()
            .unwrap()
            .insert(role.id.clone(), role.clone());
        Ok(role)
    }

    async fn update_role(&self, role_id: &str, input: UpdateRoleInput) -> Result<Role, RbacError> {
        let mut roles = self.roles.lock().unwrap();
        let role = roles
            .get_mut(role_id)
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }

        if let Some(dn) = input.display_name {
            role.display_name = Some(dn);
        }
        if let Some(desc) = input.description {
            role.description = Some(desc);
        }
        if let Some(enabled) = input.is_enabled {
            role.is_enabled = enabled;
        }
        role.updated_at = Utc::now();

        Ok(role.clone())
    }

    async fn delete_role(&self, role_id: &str) -> Result<(), RbacError> {
        let roles = self.roles.lock().unwrap();
        let role = roles
            .get(role_id)
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }

        // Check if role has active assignments
        let assignments = self.assignments.lock().unwrap();
        if assignments
            .iter()
            .any(|a| a.role_id == role_id && a.is_active)
        {
            return Err(RbacError::RoleInUse(role_id.to_string()));
        }
        drop(assignments);
        drop(roles);

        self.roles.lock().unwrap().remove(role_id);
        self.permissions.lock().unwrap().remove(role_id);
        Ok(())
    }

    async fn add_permission_to_role(
        &self,
        role_id: &str,
        permission_id: &str,
    ) -> Result<(), RbacError> {
        let roles = self.roles.lock().unwrap();
        let role = roles
            .get(role_id)
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }
        drop(roles);

        // For mock, just add a dummy permission
        let mut perms = self.permissions.lock().unwrap();
        let role_perms = perms.entry(role_id.to_string()).or_default();
        role_perms.push(Permission {
            id: permission_id.to_string(),
            resource_type: "mock".to_string(),
            action: "mock".to_string(),
            name: permission_id.to_string(),
            display_name: None,
            category: None,
            created_at: Utc::now(),
        });
        Ok(())
    }

    async fn remove_permission_from_role(
        &self,
        role_id: &str,
        permission_id: &str,
    ) -> Result<(), RbacError> {
        let roles = self.roles.lock().unwrap();
        let role = roles
            .get(role_id)
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }
        drop(roles);

        let mut perms = self.permissions.lock().unwrap();
        if let Some(role_perms) = perms.get_mut(role_id) {
            role_perms.retain(|p| p.id != permission_id);
        }
        Ok(())
    }

    async fn get_permission_by_name(&self, name: &str) -> Result<Option<Permission>, RbacError> {
        // Return a mock permission
        Ok(Some(Permission {
            id: format!("perm_{}", name.replace('.', "_")),
            resource_type: name.split('.').next().unwrap_or("unknown").to_string(),
            action: name.split('.').nth(1).unwrap_or("unknown").to_string(),
            name: name.to_string(),
            display_name: Some(name.to_string()),
            category: None,
            created_at: Utc::now(),
        }))
    }

    async fn has_permission_with_inheritance(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        project_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError> {
        let assignments = self.assignments.lock().unwrap();
        let perms = self.permissions.lock().unwrap();

        for assignment in assignments
            .iter()
            .filter(|a| a.user_id == user_id && a.is_active)
        {
            // Check scope match with inheritance
            let scope_matches = match (&assignment.scope_type[..], org_id, project_id) {
                ("system", _, _) => true,
                ("organization", Some(oid), _) => assignment.scope_id.as_deref() == Some(oid),
                ("project", _, Some(pid)) => assignment.scope_id.as_deref() == Some(pid),
                _ => false,
            };

            if scope_matches {
                if let Some(role_perms) = perms.get(&assignment.role_id) {
                    if role_perms.iter().any(|p| p.name == permission) {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}

// ============================================================
// Helper Functions
// ============================================================

fn create_test_role(id: &str, name: &str, role_type: &str) -> Role {
    let now = Utc::now();
    Role {
        id: id.to_string(),
        organization_id: None,
        name: name.to_string(),
        display_name: Some(name.to_string()),
        description: None,
        role_type: role_type.to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    }
}

fn create_test_permission(id: &str, name: &str, resource_type: &str, action: &str) -> Permission {
    Permission {
        id: id.to_string(),
        resource_type: resource_type.to_string(),
        action: action.to_string(),
        name: name.to_string(),
        display_name: Some(name.to_string()),
        category: None,
        created_at: Utc::now(),
    }
}

// ============================================================
// Tests
// ============================================================

#[tokio::test]
async fn test_list_roles() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.add_role(create_test_role("role_member", "member", "builtin"));

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .list_roles(orthic_user::rbac::ListRolesRequest::default())
        .await
        .unwrap();

    assert_eq!(response.roles.len(), 2);
}

#[tokio::test]
async fn test_get_role_with_permissions() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.set_role_permissions(
        "role_admin",
        vec![
            create_test_permission("perm_1", permissions::USER_CREATE, "user", "create"),
            create_test_permission("perm_2", permissions::USER_READ, "user", "read"),
        ],
    );

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .get_role(orthic_user::rbac::GetRoleRequest {
            role_id: "role_admin".to_string(),
        })
        .await
        .unwrap();

    assert_eq!(response.role.name, "admin");
    assert_eq!(response.permissions.len(), 2);
}

#[tokio::test]
async fn test_assign_and_revoke_role() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_member", "member", "builtin"));

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    // Assign role
    let assign_response = handler
        .assign_role(
            orthic_user::rbac::AssignRoleRequest {
                user_id: "usr_123".to_string(),
                role_id: "role_member".to_string(),
                scope_type: scope_types::ORGANIZATION.to_string(),
                scope_id: Some("org_456".to_string()),
            },
            Some("usr_admin"),
        )
        .await
        .unwrap();

    assert_eq!(assign_response.assignment.user_id, "usr_123");
    assert_eq!(assign_response.assignment.role_id, "role_member");
    assert!(assign_response.assignment.is_active);

    // Revoke role
    let revoke_response = handler
        .revoke_role(orthic_user::rbac::RevokeRoleRequest {
            assignment_id: assign_response.assignment.id.clone(),
        })
        .await
        .unwrap();

    assert!(revoke_response
        .message
        .contains(&assign_response.assignment.id));
}

#[tokio::test]
async fn test_check_permission() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::USER_CREATE,
            "user",
            "create",
        )],
    );

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_123".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_456".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    // Check granted permission
    let response = handler
        .check_permission(orthic_user::rbac::CheckPermissionRequest {
            user_id: "usr_123".to_string(),
            permission: permissions::USER_CREATE.to_string(),
            organization_id: Some("org_456".to_string()),
        })
        .await
        .unwrap();

    assert!(response.allowed);

    // Check not granted permission
    let response = handler
        .check_permission(orthic_user::rbac::CheckPermissionRequest {
            user_id: "usr_123".to_string(),
            permission: permissions::USER_DELETE.to_string(),
            organization_id: Some("org_456".to_string()),
        })
        .await
        .unwrap();

    assert!(!response.allowed);
}

#[tokio::test]
async fn test_get_user_roles() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.add_role(create_test_role("role_member", "member", "builtin"));

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_123".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_456".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });
    store.add_assignment(RoleAssignment {
        id: "ra_2".to_string(),
        user_id: "usr_123".to_string(),
        role_id: "role_member".to_string(),
        scope_type: scope_types::PROJECT.to_string(),
        scope_id: Some("proj_789".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .get_user_roles(orthic_user::rbac::GetUserRolesRequest {
            user_id: "usr_123".to_string(),
            organization_id: None,
        })
        .await
        .unwrap();

    assert_eq!(response.assignments.len(), 2);
}

#[tokio::test]
async fn test_permission_checker_implementation() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::ENDPOINT_CREATE,
            "endpoint",
            "create",
        )],
    );

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_test".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::SYSTEM.to_string(),
        scope_id: None,
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    let ctx = PermissionContext::new("usr_test");

    // Check via PermissionChecker trait
    let result = service
        .check(&ctx, permissions::ENDPOINT_CREATE)
        .await
        .unwrap();
    assert!(result.allowed);

    // Get all permissions
    let perms = service.get_permissions(&ctx).await.unwrap();
    assert!(perms.contains(permissions::ENDPOINT_CREATE));

    // Get roles
    let roles = service.get_roles(&ctx).await.unwrap();
    assert_eq!(roles.len(), 1);
    assert_eq!(roles[0].name, "admin");
}

#[tokio::test]
async fn test_scope_validation() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_member", "member", "builtin"));

    let service = Arc::new(RbacService::new(Arc::new(store)));

    // Valid organization scope
    let result = service
        .assign_role(
            "usr_1",
            "role_member",
            scope_types::ORGANIZATION,
            Some("org_1"),
            None,
        )
        .await;
    assert!(result.is_ok());

    // Invalid: organization scope without scope_id
    let result = service
        .assign_role(
            "usr_1",
            "role_member",
            scope_types::ORGANIZATION,
            None,
            None,
        )
        .await;
    assert!(matches!(result, Err(RbacError::InvalidScope { .. })));

    // Invalid: system scope with scope_id
    let result = service
        .assign_role(
            "usr_1",
            "role_member",
            scope_types::SYSTEM,
            Some("org_1"),
            None,
        )
        .await;
    assert!(matches!(result, Err(RbacError::InvalidScope { .. })));

    // Valid system scope
    let result = service
        .assign_role("usr_1", "role_member", scope_types::SYSTEM, None, None)
        .await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_role_not_found() {
    let store = MockRoleStore::new();
    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let result = handler
        .get_role(orthic_user::rbac::GetRoleRequest {
            role_id: "nonexistent".to_string(),
        })
        .await;

    assert!(matches!(result, Err(RbacError::RoleNotFound(_))));
}

#[tokio::test]
async fn test_role_type_parsing() {
    assert_eq!("admin".parse::<RoleType>().ok(), Some(RoleType::Admin));
    assert_eq!("member".parse::<RoleType>().ok(), Some(RoleType::Member));
    assert_eq!(
        "super_admin".parse::<RoleType>().ok(),
        Some(RoleType::SuperAdmin)
    );
    assert_eq!("invalid".parse::<RoleType>().ok(), None);
}

// ============================================================
// Additional Coverage Tests
// ============================================================

#[tokio::test]
async fn test_require_permission_denied() {
    let store = MockRoleStore::new();
    // User has no roles/permissions
    let service = RbacService::new(Arc::new(store));

    let result = service
        .require_permission("usr_no_perms", Some("org_1"), permissions::USER_DELETE)
        .await;

    assert!(matches!(result, Err(RbacError::PermissionDenied { .. })));
    if let Err(RbacError::PermissionDenied {
        user_id,
        permission,
        resource,
    }) = result
    {
        assert_eq!(user_id, "usr_no_perms");
        assert_eq!(permission, permissions::USER_DELETE);
        assert_eq!(resource, Some("org_1".to_string()));
    }
}

#[tokio::test]
async fn test_require_permission_granted() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::USER_DELETE,
            "user",
            "delete",
        )],
    );

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_admin".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::SYSTEM.to_string(),
        scope_id: None,
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    let result = service
        .require_permission("usr_admin", None, permissions::USER_DELETE)
        .await;

    assert!(result.is_ok());
}

#[tokio::test]
async fn test_get_role_by_name() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.add_role(create_test_role("role_viewer", "viewer", "builtin"));

    let service = RbacService::new(Arc::new(store));

    // Find existing role
    let role = service.get_role_by_name(None, "admin").await.unwrap();
    assert!(role.is_some());
    assert_eq!(role.unwrap().name, "admin");

    // Non-existing role
    let role = service.get_role_by_name(None, "nonexistent").await.unwrap();
    assert!(role.is_none());
}

#[tokio::test]
async fn test_multiple_roles_permission_merge() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_reader", "reader", "custom"));
    store.add_role(create_test_role("role_writer", "writer", "custom"));

    store.set_role_permissions(
        "role_reader",
        vec![create_test_permission(
            "perm_read",
            permissions::USER_READ,
            "user",
            "read",
        )],
    );
    store.set_role_permissions(
        "role_writer",
        vec![create_test_permission(
            "perm_write",
            permissions::USER_UPDATE,
            "user",
            "update",
        )],
    );

    let now = Utc::now();
    // User has both roles
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_multi".to_string(),
        role_id: "role_reader".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_1".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });
    store.add_assignment(RoleAssignment {
        id: "ra_2".to_string(),
        user_id: "usr_multi".to_string(),
        role_id: "role_writer".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_1".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));
    let ctx = PermissionContext::new("usr_multi").with_org("org_1");

    // Should have permissions from both roles
    let perms = service.get_permissions(&ctx).await.unwrap();
    assert!(perms.contains(permissions::USER_READ));
    assert!(perms.contains(permissions::USER_UPDATE));
    assert!(!perms.contains(permissions::USER_DELETE)); // Not granted

    // Can check both
    assert!(service
        .has_permission("usr_multi", Some("org_1"), permissions::USER_READ)
        .await
        .unwrap());
    assert!(service
        .has_permission("usr_multi", Some("org_1"), permissions::USER_UPDATE)
        .await
        .unwrap());
}

#[tokio::test]
async fn test_revoked_assignment_no_permission() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::USER_CREATE,
            "user",
            "create",
        )],
    );

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_revoke_test".to_string(),
        user_id: "usr_revoke".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::SYSTEM.to_string(),
        scope_id: None,
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    // Has permission before revoke
    assert!(service
        .has_permission("usr_revoke", None, permissions::USER_CREATE)
        .await
        .unwrap());

    // Revoke
    service.revoke_role("ra_revoke_test").await.unwrap();

    // No permission after revoke
    assert!(!service
        .has_permission("usr_revoke", None, permissions::USER_CREATE)
        .await
        .unwrap());
}

#[tokio::test]
async fn test_invalid_scope_type() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_member", "member", "builtin"));

    let service = RbacService::new(Arc::new(store));

    // Invalid scope type
    let result = service
        .assign_role("usr_1", "role_member", "invalid_scope", Some("id_1"), None)
        .await;

    assert!(matches!(result, Err(RbacError::InvalidScope { .. })));
}

#[tokio::test]
async fn test_project_scope_validation() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_member", "member", "builtin"));

    let service = RbacService::new(Arc::new(store));

    // Valid project scope
    let result = service
        .assign_role(
            "usr_1",
            "role_member",
            scope_types::PROJECT,
            Some("proj_1"),
            None,
        )
        .await;
    assert!(result.is_ok());

    // Invalid: project scope without scope_id
    let result = service
        .assign_role("usr_1", "role_member", scope_types::PROJECT, None, None)
        .await;
    assert!(matches!(result, Err(RbacError::InvalidScope { .. })));
}

#[tokio::test]
async fn test_org_specific_role_scope_validation() {
    let store = MockRoleStore::new();

    // Create an organization-specific role
    let now = Utc::now();
    let org_role = Role {
        id: "role_org_admin".to_string(),
        organization_id: Some("org_specific".to_string()),
        name: "org_admin".to_string(),
        display_name: Some("Organization Admin".to_string()),
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    };
    store.add_role(org_role);

    let service = RbacService::new(Arc::new(store));

    // Can assign to the same organization
    let result = service
        .assign_role(
            "usr_1",
            "role_org_admin",
            scope_types::ORGANIZATION,
            Some("org_specific"),
            None,
        )
        .await;
    assert!(result.is_ok());

    // Cannot assign to a different organization
    let result = service
        .assign_role(
            "usr_1",
            "role_org_admin",
            scope_types::ORGANIZATION,
            Some("org_other"),
            None,
        )
        .await;
    assert!(matches!(result, Err(RbacError::InvalidScope { .. })));
}

#[tokio::test]
async fn test_assign_nonexistent_role() {
    let store = MockRoleStore::new();
    let service = RbacService::new(Arc::new(store));

    let result = service
        .assign_role("usr_1", "nonexistent_role", scope_types::SYSTEM, None, None)
        .await;

    assert!(matches!(result, Err(RbacError::RoleNotFound(_))));
}

#[tokio::test]
async fn test_permission_check_without_roles() {
    let store = MockRoleStore::new();
    let service = RbacService::new(Arc::new(store));

    // User has no roles
    let result = service
        .has_permission("usr_no_roles", None, permissions::USER_READ)
        .await
        .unwrap();

    assert!(!result);
}

#[tokio::test]
async fn test_get_roles_for_user_without_assignments() {
    let store = MockRoleStore::new();
    let service = RbacService::new(Arc::new(store));

    let ctx = PermissionContext::new("usr_no_assignments");
    let roles = service.get_roles(&ctx).await.unwrap();

    assert!(roles.is_empty());
}

#[tokio::test]
async fn test_check_permission_denied_result() {
    let store = MockRoleStore::new();
    let service = RbacService::new(Arc::new(store));

    let ctx = PermissionContext::new("usr_test");
    let result = service.check(&ctx, permissions::ROLE_MANAGE).await.unwrap();

    assert!(!result.allowed);
    assert!(result.reason.is_some());
    assert!(result.reason.unwrap().contains("not granted"));
}

#[tokio::test]
async fn test_handler_with_organization_filter() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    // List roles with organization filter
    let response = handler
        .list_roles(orthic_user::rbac::ListRolesRequest {
            organization_id: Some("org_123".to_string()),
        })
        .await
        .unwrap();

    // Should still return system roles (mock doesn't filter, but API is tested)
    assert!(!response.roles.is_empty());
}

// ============================================================
// P2: Custom Role CRUD Tests
// ============================================================

#[tokio::test]
async fn test_create_custom_role() {
    let store = MockRoleStore::new();
    let service = RbacService::new(Arc::new(store));

    let input = CreateRoleInput {
        organization_id: Some("org_123".to_string()),
        name: "developer".to_string(),
        display_name: Some("Developer".to_string()),
        description: Some("Can manage code resources".to_string()),
    };

    let role = service.create_role(input).await.unwrap();

    assert_eq!(role.name, "developer");
    assert_eq!(role.role_type, "custom");
    assert!(role.id.starts_with("role_"));
    assert!(role.is_enabled);
    assert_eq!(role.organization_id, Some("org_123".to_string()));
}

#[tokio::test]
async fn test_create_duplicate_role_error() {
    let store = MockRoleStore::new();
    let service = RbacService::new(Arc::new(store));

    let input = CreateRoleInput {
        organization_id: Some("org_123".to_string()),
        name: "developer".to_string(),
        display_name: None,
        description: None,
    };

    // First creation succeeds
    service.create_role(input.clone()).await.unwrap();

    // Second creation fails
    let result = service.create_role(input).await;
    assert!(matches!(result, Err(RbacError::RoleDuplicate { .. })));
}

#[tokio::test]
async fn test_update_custom_role() {
    let store = MockRoleStore::new();

    // Create a custom role first
    let now = Utc::now();
    let role = Role {
        id: "role_custom_1".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "developer".to_string(),
        display_name: Some("Developer".to_string()),
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    };
    store.add_role(role);

    let service = RbacService::new(Arc::new(store));

    let input = UpdateRoleInput {
        display_name: Some("Senior Developer".to_string()),
        description: Some("Updated description".to_string()),
        is_enabled: Some(false),
    };

    let updated = service.update_role("role_custom_1", input).await.unwrap();

    assert_eq!(updated.display_name, Some("Senior Developer".to_string()));
    assert_eq!(updated.description, Some("Updated description".to_string()));
    assert!(!updated.is_enabled);
}

#[tokio::test]
async fn test_cannot_update_builtin_role() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));

    let service = RbacService::new(Arc::new(store));

    let input = UpdateRoleInput {
        display_name: Some("Modified Admin".to_string()),
        ..Default::default()
    };

    let result = service.update_role("role_admin", input).await;
    assert!(matches!(result, Err(RbacError::CannotModifyBuiltin(_))));
}

#[tokio::test]
async fn test_delete_custom_role() {
    let store = MockRoleStore::new();

    let now = Utc::now();
    let role = Role {
        id: "role_delete_me".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "temp_role".to_string(),
        display_name: None,
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    };
    store.add_role(role);

    let service = RbacService::new(Arc::new(store.clone()));

    // Delete succeeds
    service.delete_role("role_delete_me").await.unwrap();

    // Role no longer exists
    let role = service.get_role("role_delete_me").await.unwrap();
    assert!(role.is_none());
}

#[tokio::test]
async fn test_cannot_delete_builtin_role() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));

    let service = RbacService::new(Arc::new(store));

    let result = service.delete_role("role_admin").await;
    assert!(matches!(result, Err(RbacError::CannotModifyBuiltin(_))));
}

#[tokio::test]
async fn test_cannot_delete_role_in_use() {
    let store = MockRoleStore::new();

    let now = Utc::now();
    let role = Role {
        id: "role_in_use".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "used_role".to_string(),
        display_name: None,
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    };
    store.add_role(role);

    // Assign role to a user
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_123".to_string(),
        role_id: "role_in_use".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_123".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    let result = service.delete_role("role_in_use").await;
    assert!(matches!(result, Err(RbacError::RoleInUse(_))));
}

#[tokio::test]
async fn test_add_permission_to_role() {
    let store = MockRoleStore::new();

    let now = Utc::now();
    let role = Role {
        id: "role_custom".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "custom_role".to_string(),
        display_name: None,
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    };
    store.add_role(role);

    let service = RbacService::new(Arc::new(store.clone()));

    // Add permission
    service
        .add_permission_to_role("role_custom", permissions::ENDPOINT_CREATE)
        .await
        .unwrap();

    // Verify permission was added
    let perms = service.get_role_permissions("role_custom").await.unwrap();
    assert!(!perms.is_empty());
}

#[tokio::test]
async fn test_cannot_add_permission_to_builtin_role() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "builtin"));

    let service = RbacService::new(Arc::new(store));

    let result = service
        .add_permission_to_role("role_admin", permissions::SSO_MANAGE)
        .await;
    assert!(matches!(result, Err(RbacError::CannotModifyBuiltin(_))));
}

#[tokio::test]
async fn test_remove_permission_from_role() {
    let store = MockRoleStore::new();

    let now = Utc::now();
    let role = Role {
        id: "role_custom".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "custom_role".to_string(),
        display_name: None,
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    };
    store.add_role(role);
    store.set_role_permissions(
        "role_custom",
        vec![create_test_permission(
            "perm_endpoint_create",
            permissions::ENDPOINT_CREATE,
            "endpoint",
            "create",
        )],
    );

    let service = RbacService::new(Arc::new(store));

    // Remove permission
    service
        .remove_permission_from_role("role_custom", permissions::ENDPOINT_CREATE)
        .await
        .unwrap();
}

// ============================================================
// P2: Permission Inheritance Tests
// ============================================================

#[tokio::test]
async fn test_permission_inheritance_org_to_project() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "custom"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::ENDPOINT_CREATE,
            "endpoint",
            "create",
        )],
    );

    let now = Utc::now();
    // User has org-level admin role
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_org_admin".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_123".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    // Check permission at org level
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_org_admin",
            Some("org_123"),
            None,
            permissions::ENDPOINT_CREATE,
        )
        .await
        .unwrap();
    assert!(has_perm);

    // Check permission at project level (should inherit from org)
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_org_admin",
            Some("org_123"),
            Some("proj_456"),
            permissions::ENDPOINT_CREATE,
        )
        .await
        .unwrap();
    assert!(has_perm);
}

#[tokio::test]
async fn test_permission_inheritance_system_scope() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_super", "super_admin", "custom"));
    store.set_role_permissions(
        "role_super",
        vec![create_test_permission(
            "perm_1",
            permissions::SSO_MANAGE,
            "sso",
            "manage",
        )],
    );

    let now = Utc::now();
    // User has system-level super admin role
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_super".to_string(),
        role_id: "role_super".to_string(),
        scope_type: scope_types::SYSTEM.to_string(),
        scope_id: None,
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    // System scope should have permission everywhere
    let has_perm = service
        .has_permission_with_inheritance("usr_super", None, None, permissions::SSO_MANAGE)
        .await
        .unwrap();
    assert!(has_perm);

    // Even in org context
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_super",
            Some("any_org"),
            None,
            permissions::SSO_MANAGE,
        )
        .await
        .unwrap();
    assert!(has_perm);

    // Even in project context
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_super",
            Some("any_org"),
            Some("any_proj"),
            permissions::SSO_MANAGE,
        )
        .await
        .unwrap();
    assert!(has_perm);
}

#[tokio::test]
async fn test_permission_inheritance_project_only() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_proj", "project_member", "custom"));
    store.set_role_permissions(
        "role_proj",
        vec![create_test_permission(
            "perm_1",
            permissions::ENDPOINT_USE,
            "endpoint",
            "use",
        )],
    );

    let now = Utc::now();
    // User has project-level role only
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_proj".to_string(),
        role_id: "role_proj".to_string(),
        scope_type: scope_types::PROJECT.to_string(),
        scope_id: Some("proj_specific".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    // Has permission in specific project
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_proj",
            Some("org_123"),
            Some("proj_specific"),
            permissions::ENDPOINT_USE,
        )
        .await
        .unwrap();
    assert!(has_perm);

    // No permission in different project
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_proj",
            Some("org_123"),
            Some("proj_other"),
            permissions::ENDPOINT_USE,
        )
        .await
        .unwrap();
    assert!(!has_perm);

    // No permission at org level
    let has_perm = service
        .has_permission_with_inheritance(
            "usr_proj",
            Some("org_123"),
            None,
            permissions::ENDPOINT_USE,
        )
        .await
        .unwrap();
    assert!(!has_perm);
}

#[tokio::test]
async fn test_require_permission_with_inheritance() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "custom"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::USER_CREATE,
            "user",
            "create",
        )],
    );

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_admin".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_123".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = RbacService::new(Arc::new(store));

    // Should succeed
    let result = service
        .require_permission_with_inheritance(
            "usr_admin",
            Some("org_123"),
            Some("proj_456"),
            permissions::USER_CREATE,
        )
        .await;
    assert!(result.is_ok());

    // Should fail for permission not granted
    let result = service
        .require_permission_with_inheritance(
            "usr_admin",
            Some("org_123"),
            Some("proj_456"),
            permissions::USER_DELETE,
        )
        .await;
    assert!(matches!(result, Err(RbacError::PermissionDenied { .. })));
}

#[tokio::test]
async fn test_handler_create_role() {
    let store = MockRoleStore::new();
    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .create_role(orthic_user::rbac::CreateRoleRequest {
            organization_id: Some("org_123".to_string()),
            name: "test_role".to_string(),
            display_name: Some("Test Role".to_string()),
            description: None,
        })
        .await
        .unwrap();

    assert_eq!(response.role.name, "test_role");
    assert_eq!(response.role.role_type, "custom");
}

#[tokio::test]
async fn test_handler_update_role() {
    let store = MockRoleStore::new();

    let now = Utc::now();
    store.add_role(Role {
        id: "role_to_update".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "updatable".to_string(),
        display_name: Some("Old Name".to_string()),
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    });

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .update_role(orthic_user::rbac::UpdateRoleRequest {
            role_id: "role_to_update".to_string(),
            display_name: Some("New Name".to_string()),
            description: Some("New desc".to_string()),
            is_enabled: None,
        })
        .await
        .unwrap();

    assert_eq!(response.role.display_name, Some("New Name".to_string()));
}

#[tokio::test]
async fn test_handler_delete_role() {
    let store = MockRoleStore::new();

    let now = Utc::now();
    store.add_role(Role {
        id: "role_to_delete".to_string(),
        organization_id: Some("org_123".to_string()),
        name: "deletable".to_string(),
        display_name: None,
        description: None,
        role_type: "custom".to_string(),
        is_enabled: true,
        created_at: now,
        updated_at: now,
    });

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .delete_role(orthic_user::rbac::DeleteRoleRequest {
            role_id: "role_to_delete".to_string(),
        })
        .await
        .unwrap();

    assert!(response.message.contains("deleted"));
}

#[tokio::test]
async fn test_handler_check_permission_with_inheritance() {
    let store = MockRoleStore::new();
    store.add_role(create_test_role("role_admin", "admin", "custom"));
    store.set_role_permissions(
        "role_admin",
        vec![create_test_permission(
            "perm_1",
            permissions::ENDPOINT_CREATE,
            "endpoint",
            "create",
        )],
    );

    let now = Utc::now();
    store.add_assignment(RoleAssignment {
        id: "ra_1".to_string(),
        user_id: "usr_test".to_string(),
        role_id: "role_admin".to_string(),
        scope_type: scope_types::ORGANIZATION.to_string(),
        scope_id: Some("org_123".to_string()),
        assigned_by: None,
        valid_from: now,
        valid_until: None,
        is_active: true,
        created_at: now,
    });

    let service = Arc::new(RbacService::new(Arc::new(store)));
    let handler = RbacHandler::new(service);

    let response = handler
        .check_permission_with_inheritance(orthic_user::rbac::CheckPermissionInheritanceRequest {
            user_id: "usr_test".to_string(),
            permission: permissions::ENDPOINT_CREATE.to_string(),
            organization_id: Some("org_123".to_string()),
            project_id: Some("proj_456".to_string()),
        })
        .await
        .unwrap();

    assert!(response.allowed);
}
