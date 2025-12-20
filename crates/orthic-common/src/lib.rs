//! Orthic common types and traits.

mod orthic_error;
mod id;
mod logid;
pub mod redis_keys;

pub use orthic_error::{ErrorCode, IntoOrthicError, OrthicError};
pub use id::Id;
pub use logid::LogId;

/// Result type using OrthicError.
pub type Result<T> = std::result::Result<T, OrthicError>;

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
