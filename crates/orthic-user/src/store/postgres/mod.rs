//! PostgreSQL implementation of storage traits.
//!
//! This module provides PostgreSQL-backed implementations of all storage traits
//! defined in the parent module. Each store is implemented in its own submodule
//! for maintainability.

mod audit;
mod helpers;
mod identity;
mod organizations;
mod roles;
mod sessions;
mod social;
mod tokens;
mod users;

pub use audit::PgAuthAuditStore;
pub use identity::{PgIdentityProviderStore, PgUserIdentityStore};
pub use organizations::{PgOrganizationStore, PgProjectStore};
pub use roles::PgRoleStore;
pub use sessions::PgSessionStore;
pub use social::{PgSocialAccountStore, PgSocialMergeTokenStore};
pub use tokens::{PgPhoneCodeStore, PgResetTokenStore};
pub use users::PgUserStore;
