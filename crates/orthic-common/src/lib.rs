//! Orthic common types and traits.

mod id;
mod logid;
mod orthic_error;
pub mod pricing;
pub mod redis_keys;

pub use id::Id;
pub use logid::LogId;
pub use orthic_error::{ErrorCode, IntoOrthicError, OrthicError};
pub use pricing::{
    calculate_cost, calculate_cost_detailed, CacheMultipliers, CostBreakdown, ModelPricing,
    PricingRegistry, PricingTier, TokenUsage, COST_PRECISION,
};

/// Result type using OrthicError.
pub type Result<T> = std::result::Result<T, OrthicError>;

/// Request context passed through the pipeline.
#[derive(Debug, Clone)]
pub struct Context {
    pub logid: Id,
    pub tenant_id: Option<String>,
    pub user_id: Option<String>,
}

impl Context {
    pub fn new() -> Self {
        Self {
            logid: Id::new(),
            tenant_id: None,
            user_id: None,
        }
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}
