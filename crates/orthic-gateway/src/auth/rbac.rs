//! Role-based access control.

use std::collections::{HashMap, HashSet};

/// Permission.
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct Permission {
    pub resource: String,
    pub action: String,
}

impl Permission {
    pub fn new(resource: &str, action: &str) -> Self {
        Self {
            resource: resource.into(),
            action: action.into(),
        }
    }
}

/// Role definition.
#[derive(Debug, Clone)]
pub struct Role {
    pub name: String,
    pub permissions: HashSet<Permission>,
}

impl Role {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            permissions: HashSet::new(),
        }
    }

    pub fn add_permission(&mut self, perm: Permission) {
        self.permissions.insert(perm);
    }
}

/// RBAC manager.
pub struct Rbac {
    roles: HashMap<String, Role>,
}

impl Rbac {
    pub fn new() -> Self {
        Self {
            roles: HashMap::new(),
        }
    }

    pub fn add_role(&mut self, role: Role) {
        self.roles.insert(role.name.clone(), role);
    }

    pub fn check(&self, role_name: &str, resource: &str, action: &str) -> bool {
        let perm = Permission::new(resource, action);
        self.roles
            .get(role_name)
            .is_some_and(|r| r.permissions.contains(&perm))
    }
}

impl Default for Rbac {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permission_creation() {
        let perm = Permission::new("routes", "read");
        assert_eq!(perm.resource, "routes");
        assert_eq!(perm.action, "read");
    }

    #[test]
    fn test_permission_equality() {
        let perm1 = Permission::new("routes", "read");
        let perm2 = Permission::new("routes", "read");
        let perm3 = Permission::new("routes", "write");
        assert_eq!(perm1, perm2);
        assert_ne!(perm1, perm3);
    }

    #[test]
    fn test_permission_hash_consistency() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(Permission::new("routes", "read"));
        set.insert(Permission::new("routes", "read")); // duplicate
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn test_role_creation() {
        let role = Role::new("admin");
        assert_eq!(role.name, "admin");
        assert!(role.permissions.is_empty());
    }

    #[test]
    fn test_role_add_permission() {
        let mut role = Role::new("editor");
        role.add_permission(Permission::new("routes", "read"));
        role.add_permission(Permission::new("routes", "write"));
        assert_eq!(role.permissions.len(), 2);
    }

    #[test]
    fn test_role_add_duplicate_permission() {
        let mut role = Role::new("editor");
        role.add_permission(Permission::new("routes", "read"));
        role.add_permission(Permission::new("routes", "read")); // duplicate
        assert_eq!(role.permissions.len(), 1);
    }

    #[test]
    fn test_rbac_check_allowed() {
        let mut rbac = Rbac::new();
        let mut admin = Role::new("admin");
        admin.add_permission(Permission::new("routes", "read"));
        admin.add_permission(Permission::new("routes", "write"));
        admin.add_permission(Permission::new("providers", "read"));
        rbac.add_role(admin);

        assert!(rbac.check("admin", "routes", "read"));
        assert!(rbac.check("admin", "routes", "write"));
        assert!(rbac.check("admin", "providers", "read"));
    }

    #[test]
    fn test_rbac_check_denied() {
        let mut rbac = Rbac::new();
        let mut viewer = Role::new("viewer");
        viewer.add_permission(Permission::new("routes", "read"));
        rbac.add_role(viewer);

        assert!(!rbac.check("viewer", "routes", "write"));
        assert!(!rbac.check("viewer", "providers", "read"));
    }

    #[test]
    fn test_rbac_check_unknown_role() {
        let rbac = Rbac::new();
        assert!(!rbac.check("nonexistent", "routes", "read"));
    }

    #[test]
    fn test_rbac_multiple_roles() {
        let mut rbac = Rbac::new();

        let mut admin = Role::new("admin");
        admin.add_permission(Permission::new("routes", "read"));
        admin.add_permission(Permission::new("routes", "write"));
        admin.add_permission(Permission::new("routes", "delete"));
        rbac.add_role(admin);

        let mut viewer = Role::new("viewer");
        viewer.add_permission(Permission::new("routes", "read"));
        rbac.add_role(viewer);

        // Admin has all permissions
        assert!(rbac.check("admin", "routes", "read"));
        assert!(rbac.check("admin", "routes", "write"));
        assert!(rbac.check("admin", "routes", "delete"));

        // Viewer only has read
        assert!(rbac.check("viewer", "routes", "read"));
        assert!(!rbac.check("viewer", "routes", "write"));
        assert!(!rbac.check("viewer", "routes", "delete"));
    }

    #[test]
    fn test_rbac_default() {
        let rbac = Rbac::default();
        assert!(!rbac.check("any", "any", "any"));
    }

    #[test]
    fn test_rbac_override_role() {
        let mut rbac = Rbac::new();

        let mut role_v1 = Role::new("editor");
        role_v1.add_permission(Permission::new("routes", "read"));
        rbac.add_role(role_v1);

        // Override with new role definition
        let mut role_v2 = Role::new("editor");
        role_v2.add_permission(Permission::new("providers", "write"));
        rbac.add_role(role_v2);

        // Old permission gone, new one present
        assert!(!rbac.check("editor", "routes", "read"));
        assert!(rbac.check("editor", "providers", "write"));
    }
}
