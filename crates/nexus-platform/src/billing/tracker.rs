//! Cost tracking.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

/// Cost record.
#[derive(Debug, Clone)]
pub struct CostRecord {
    pub tenant_id: String,
    pub workflow_id: String,
    pub run_id: String,
    pub provider: String,
    pub model: String,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub cost_usd: f64,
    pub timestamp: SystemTime,
}

/// Cost tracker.
pub struct CostTracker {
    records: Mutex<Vec<CostRecord>>,
}

impl CostTracker {
    pub fn new() -> Self {
        Self {
            records: Mutex::new(Vec::new()),
        }
    }

    pub fn record(&self, record: CostRecord) {
        let mut records = self.records.lock().unwrap();
        records.push(record);
    }

    pub fn get_by_tenant(&self, tenant_id: &str) -> Vec<CostRecord> {
        let records = self.records.lock().unwrap();
        records
            .iter()
            .filter(|r| r.tenant_id == tenant_id)
            .cloned()
            .collect()
    }

    pub fn total_cost(&self, tenant_id: &str) -> f64 {
        let records = self.records.lock().unwrap();
        records
            .iter()
            .filter(|r| r.tenant_id == tenant_id)
            .map(|r| r.cost_usd)
            .sum()
    }

    pub fn cost_by_model(&self, tenant_id: &str) -> HashMap<String, f64> {
        let records = self.records.lock().unwrap();
        let mut by_model: HashMap<String, f64> = HashMap::new();
        for record in records.iter().filter(|r| r.tenant_id == tenant_id) {
            *by_model.entry(record.model.clone()).or_default() += record.cost_usd;
        }
        by_model
    }
}

impl Default for CostTracker {
    fn default() -> Self {
        Self::new()
    }
}
