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

/// Mask the password portion of a database URL for safe logging.
///
/// Replaces the password between the last `:` before `@` and the `@` with `****`.
/// Returns the original string unchanged if it doesn't match the expected pattern.
pub fn mask_db_password(url: &str) -> String {
    if let Some(at_pos) = url.find('@') {
        if let Some(colon_pos) = url[..at_pos].rfind(':') {
            let scheme_end = url.find("://").map(|p| p + 3).unwrap_or(0);
            if colon_pos > scheme_end {
                return format!("{}:****{}", &url[..colon_pos], &url[at_pos..]);
            }
        }
    }
    url.to_string()
}
