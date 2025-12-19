//! Orthic common types and traits.

mod biz_error;
mod error;
mod id;
mod logid;

pub use biz_error::{BizError, ErrorCode, IntoBizError};
pub use orthic_telemetry::FromBizError;
pub use error::{Error, Result};
pub use id::Id;
pub use logid::LogId;

/// Request context passed through the pipeline.
#[derive(Debug, Clone)]
pub struct Context {
    pub request_id: Id,
    pub tenant_id: Option<String>,
    pub user_id: Option<String>,
}

impl Context {
    pub fn new() -> Self {
        Self {
            request_id: Id::new(),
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
