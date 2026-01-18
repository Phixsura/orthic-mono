//! Orthic Storage Layer.
//!
//! Provides PostgreSQL-backed storage for Airlock API gateway.
//!
//! # Architecture
//!
//! ```text
//! Provider (model source)
//!     ↓
//! Endpoint (model entry point with quota)
//!     ↓
//! API Key (access credential)
//! ```
//!
//! # Security
//!
//! Provider API keys use `SecretString` for memory protection:
//! - Auto-zeroized on drop
//! - Redacted in Debug/Display
//! - Use `provider.api_key_plaintext()` for brief exposure

mod audit;
pub mod billing;
mod cached;
mod chat_log;
pub mod encryption;
mod error;
mod feedback;
mod id;
pub mod models;
mod organization;
mod pii_rule;
mod pool;
mod sso_config;
mod store;
mod webhook;
mod workspace;

pub use audit::*;
pub use chat_log::{ChatLogQuery, ChatLogStats, ChatLogStore, StatsGroupBy};
pub use feedback::{FeedbackHistoryQuery, FeedbackQuery, FeedbackStats, FeedbackStatsGroupBy, FeedbackStore};
pub use pii_rule::PiiRuleStore;
// Explicit exports from billing to avoid ambiguous glob re-exports with models
pub use billing::{
    BillingMode, BillingStore, EndpointUsage, NewCreditAccount, NewUsageCost, TransactionType,
    UsageSummary,
};
pub use cached::{CacheConfig, CacheMetrics, GatewayCache};
pub use encryption::{
    create_encryption_service, create_master_key_provider, DekStrategy, EncryptedData,
    EncryptionConfig, EncryptionError, EncryptionService, MasterKeySource,
};
pub use error::StorageError;
pub use id::{gen_id, hash_key, IdPrefix};
pub use models::*;
pub use organization::*;
pub use pool::{create_pool, health_check, DbPool};
pub use sso_config::SsoConfigStore;
pub use store::Store;
pub use webhook::*;
pub use workspace::WorkspaceStore;
