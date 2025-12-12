//! Tenant manager.

use std::collections::HashMap;
use std::sync::Mutex;

/// Tenant.
#[derive(Debug, Clone)]
pub struct Tenant {
    pub id: String,
    pub name: String,
    pub config: HashMap<String, String>,
}

/// Tenant manager.
pub struct TenantManager {
    tenants: Mutex<HashMap<String, Tenant>>,
}

impl TenantManager {
    pub fn new() -> Self {
        Self {
            tenants: Mutex::new(HashMap::new()),
        }
    }

    pub fn create(&self, tenant: Tenant) {
        let mut tenants = self.tenants.lock().unwrap();
        tenants.insert(tenant.id.clone(), tenant);
    }

    pub fn get(&self, id: &str) -> Option<Tenant> {
        let tenants = self.tenants.lock().unwrap();
        tenants.get(id).cloned()
    }

    pub fn list(&self) -> Vec<Tenant> {
        let tenants = self.tenants.lock().unwrap();
        tenants.values().cloned().collect()
    }
}

impl Default for TenantManager {
    fn default() -> Self {
        Self::new()
    }
}
