//! Orthic common types and traits.

mod id;
mod logid;
mod orthic_error;
pub mod redis_keys;
pub mod region;

pub use id::Id;
pub use logid::LogId;
pub use orthic_error::{ErrorCode, IntoOrthicError, OrthicError};
pub use region::RegionConfig;

/// Result type using OrthicError.
pub type Result<T> = std::result::Result<T, OrthicError>;
