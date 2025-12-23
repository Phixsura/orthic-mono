//! orthic-settings - Database-driven settings configuration system.
//!
//! This crate provides a complete solution for managing application settings with:
//!
//! - **Database persistence** - Settings stored in PostgreSQL
//! - **2-layer scope hierarchy** - Global → Tenant inheritance
//! - **Hot-reload** - Real-time updates via Redis Pub/Sub or polling
//! - **Caching** - In-memory cache with TTL and statistics
//! - **Type safety** - Strongly typed values with validation
//! - **Audit logging** - Complete change history
//!
//! # Quick Start
//!
//! ```rust,ignore
//! use orthic_settings::{
//!     PgSettingsStore, CachedSettingsStore, CacheConfig,
//!     SettingsReloader, ReloaderConfig,
//!     Scope, SettingValue, SetOptions,
//!     SettingsStoreExt,
//! };
//! use sqlx::PgPool;
//! use std::sync::Arc;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Connect to database
//!     let pool = PgPool::connect("postgres://localhost/mydb").await?;
//!
//!     // Create stores
//!     let pg_store = PgSettingsStore::new(pool);
//!     let cached_store = Arc::new(CachedSettingsStore::new(pg_store, CacheConfig::default()));
//!
//!     // Start hot-reload
//!     let reloader = Arc::new(SettingsReloader::new(
//!         cached_store.clone(),
//!         ReloaderConfig::default(),
//!     ));
//!     reloader.clone().spawn_polling();
//!
//!     // Read settings
//!     let pii_action: String = cached_store
//!         .get("pii.action", &Scope::Tenant("acme".into()))
//!         .await?;
//!
//!     // Write settings
//!     cached_store
//!         .set(
//!             "pii.action",
//!             &Scope::Tenant("acme".into()),
//!             SettingValue::String("mask".into()),
//!             SetOptions::with_actor("admin"),
//!         )
//!         .await?;
//!
//!     Ok(())
//! }
//! ```
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                     Application Code                         │
//! └───────────────────────────┬─────────────────────────────────┘
//!                             │
//!                     ┌───────▼───────┐
//!                     │SettingsReloader│ ← Hot-reload via Redis/Polling
//!                     └───────┬───────┘
//!                             │
//!                     ┌───────▼───────┐
//!                     │CachedSettings │ ← In-memory cache with TTL
//!                     │    Store      │
//!                     └───────┬───────┘
//!                             │
//!                     ┌───────▼───────┐
//!                     │ PgSettingsStore│ ← PostgreSQL persistence
//!                     └───────┬───────┘
//!                             │
//!                     ┌───────▼───────┐
//!                     │   PostgreSQL   │
//!                     │  - definitions │
//!                     │  - values      │
//!                     │  - audit_log   │
//!                     └───────────────┘
//! ```
//!
//! # Scope Hierarchy
//!
//! Settings support a 2-layer scope hierarchy:
//!
//! 1. **Tenant** - Organization/enterprise-specific overrides
//! 2. **Global** - Platform-wide defaults
//!
//! When reading a setting, the system checks the scope chain from highest
//! to lowest priority and returns the first value found.
//!
//! ```text
//! Tenant("acme")  →  Global  →  Definition Default
//!       ↑              ↑              ↑
//!  First match     Fallback     Last resort
//! ```
//!
//! # Features
//!
//! - `redis` - Enables Redis Pub/Sub for real-time hot-reload

pub mod cache;
pub mod error;
pub mod pg_store;
pub mod store;
pub mod subscriber;
pub mod types;

// Re-export main types
pub use cache::{CacheConfig, CacheStats, CacheStatsSnapshot, CachedSettingsStore};
pub use error::{Result, SettingsError};
pub use pg_store::PgSettingsStore;
pub use store::{AuditLogEntry, ListOptions, SetOptions, SettingsStore, SettingsStoreExt};
pub use subscriber::{ChangeCallback, ReloaderConfig, SettingsReloader};
pub use types::{
    ChangeAction, InheritanceEntry, Scope, SettingChangedEvent, SettingDefinition, SettingRecord,
    SettingValue, SettingWithSource, ValueType,
};

/// Prelude module for convenient imports.
///
/// ```rust,ignore
/// use orthic_settings::prelude::*;
/// ```
pub mod prelude {
    pub use crate::cache::{CacheConfig, CachedSettingsStore};
    pub use crate::error::{Result, SettingsError};
    pub use crate::pg_store::PgSettingsStore;
    pub use crate::store::{SetOptions, SettingsStore, SettingsStoreExt};
    pub use crate::subscriber::{ReloaderConfig, SettingsReloader};
    pub use crate::types::{Scope, SettingDefinition, SettingValue, ValueType};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scope_display() {
        assert_eq!(Scope::Global.to_string(), "global");
        assert_eq!(Scope::Tenant("acme".into()).to_string(), "tenant:acme");
    }

    #[test]
    fn test_setting_value_from() {
        let s = SettingValue::from("hello");
        assert_eq!(s.as_str(), Some("hello"));

        let n = SettingValue::from(42i64);
        assert_eq!(n.as_i64(), Some(42));

        let b = SettingValue::from(true);
        assert_eq!(b.as_bool(), Some(true));
    }

    #[test]
    fn test_scope_chain() {
        let global = Scope::Global;
        assert_eq!(global.chain().len(), 1);

        let tenant = Scope::Tenant("test".into());
        assert_eq!(tenant.chain().len(), 2);
        assert_eq!(tenant.chain()[0], Scope::Tenant("test".into()));
        assert_eq!(tenant.chain()[1], Scope::Global);
    }
}
