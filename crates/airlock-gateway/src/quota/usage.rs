//! Usage tracking.

/// Usage type.
#[derive(Debug, Clone, Copy)]
pub enum UsageType {
    Requests,
    Tokens,
    Cost,
}

/// Quota usage record.
#[derive(Debug, Clone)]
pub struct QuotaUsage {
    pub tenant_id: String,
    pub usage_type: UsageType,
    pub used: u64,
    pub limit: u64,
}

impl QuotaUsage {
    pub fn remaining(&self) -> u64 {
        self.limit.saturating_sub(self.used)
    }

    pub fn is_exceeded(&self) -> bool {
        self.used >= self.limit
    }
}
