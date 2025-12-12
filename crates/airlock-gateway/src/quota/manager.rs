//! Quota manager.

use super::{QuotaUsage, UsageType};
use std::collections::HashMap;
use std::sync::Mutex;

/// Quota manager.
pub struct QuotaManager {
    quotas: Mutex<HashMap<String, QuotaUsage>>,
}

impl QuotaManager {
    pub fn new() -> Self {
        Self {
            quotas: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_limit(&self, tenant_id: &str, usage_type: UsageType, limit: u64) {
        let mut quotas = self.quotas.lock().unwrap();
        let key = format!("{}:{:?}", tenant_id, usage_type);
        quotas.insert(
            key,
            QuotaUsage {
                tenant_id: tenant_id.into(),
                usage_type,
                used: 0,
                limit,
            },
        );
    }

    pub fn check(&self, tenant_id: &str, usage_type: UsageType) -> Option<QuotaUsage> {
        let quotas = self.quotas.lock().unwrap();
        let key = format!("{}:{:?}", tenant_id, usage_type);
        quotas.get(&key).cloned()
    }

    pub fn record(&self, tenant_id: &str, usage_type: UsageType, amount: u64) {
        let mut quotas = self.quotas.lock().unwrap();
        let key = format!("{}:{:?}", tenant_id, usage_type);
        if let Some(usage) = quotas.get_mut(&key) {
            usage.used += amount;
        }
    }
}

impl Default for QuotaManager {
    fn default() -> Self {
        Self::new()
    }
}
