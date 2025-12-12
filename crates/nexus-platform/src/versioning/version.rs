//! Version management.

use std::collections::HashMap;
use std::sync::Mutex;

/// Workflow version.
#[derive(Debug, Clone)]
pub struct Version {
    pub workflow_id: String,
    pub version: String,
    pub traffic_weight: u8,
    pub is_active: bool,
}

/// Version manager for canary deployments.
pub struct VersionManager {
    versions: Mutex<HashMap<String, Vec<Version>>>,
}

impl VersionManager {
    pub fn new() -> Self {
        Self {
            versions: Mutex::new(HashMap::new()),
        }
    }

    pub fn publish(&self, version: Version) {
        let mut versions = self.versions.lock().unwrap();
        versions
            .entry(version.workflow_id.clone())
            .or_default()
            .push(version);
    }

    pub fn get_versions(&self, workflow_id: &str) -> Vec<Version> {
        let versions = self.versions.lock().unwrap();
        versions.get(workflow_id).cloned().unwrap_or_default()
    }

    pub fn set_traffic(&self, workflow_id: &str, version: &str, weight: u8) {
        let mut versions = self.versions.lock().unwrap();
        if let Some(workflow_versions) = versions.get_mut(workflow_id) {
            for v in workflow_versions {
                if v.version == version {
                    v.traffic_weight = weight;
                }
            }
        }
    }
}

impl Default for VersionManager {
    fn default() -> Self {
        Self::new()
    }
}
