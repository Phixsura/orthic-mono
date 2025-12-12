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
