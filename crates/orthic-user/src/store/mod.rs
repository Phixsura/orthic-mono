//! Storage layer for orthic-user.
//!
//! Defines traits for user, organization, and session storage.
//! Default implementations use PostgreSQL via sqlx.

pub mod postgres;
pub mod traits;

#[cfg(feature = "redis")]
pub mod redis;

pub use async_trait::async_trait;
pub use postgres::{
    PgAuthAuditStore, PgIdentityProviderStore, PgOrganizationStore, PgPhoneCodeStore,
    PgProjectStore, PgResetTokenStore, PgRoleStore, PgSessionStore, PgSocialAccountStore,
    PgSocialMergeTokenStore, PgUserIdentityStore, PgUserStore,
};

#[cfg(feature = "redis")]
pub use redis::RedisOAuthStateStore;

// Re-export all traits and types from the traits module
pub use traits::*;

// ============================================================
// Pagination Constants
// ============================================================

/// Default pagination limit.
pub const DEFAULT_PAGE_LIMIT: i64 = 20;

/// Maximum pagination limit to prevent resource exhaustion.
pub const MAX_PAGE_LIMIT: i64 = 1000;

/// Maximum pagination offset to prevent full table scans.
/// With MAX_PAGE_LIMIT=1000, this allows accessing up to 100 million records.
pub const MAX_PAGE_OFFSET: i64 = 100_000;

/// Sanitize pagination limit to be within bounds.
///
/// Returns `DEFAULT_PAGE_LIMIT` if `limit` is 0, otherwise caps at `MAX_PAGE_LIMIT`.
#[inline]
pub fn sanitize_limit(limit: i64) -> i64 {
    if limit == 0 {
        DEFAULT_PAGE_LIMIT
    } else {
        limit.min(MAX_PAGE_LIMIT)
    }
}

/// Sanitize pagination offset to prevent full table scans.
///
/// Caps offset at `MAX_PAGE_OFFSET` to prevent resource exhaustion attacks.
#[inline]
pub fn sanitize_offset(offset: i64) -> i64 {
    offset.min(MAX_PAGE_OFFSET)
}
