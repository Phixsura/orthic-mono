//! Orthic Storage Layer.
//!
//! Provides PostgreSQL-backed storage for Orthic Gateway API gateway.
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
mod session_store;
mod sso_config;
mod store;
mod webhook;
mod workspace;

// Explicit re-exports (prefer explicit over glob for clarity)
pub use audit::{
    AuditAction, AuditActorType, AuditLogQuery, AuditResourceType, AuditStatus, AuditStore,
};
pub use billing::{
    BillingMode, BillingStore, EndpointUsage, MonthlyUsageSummary, NewCreditAccount, NewUsageCost,
    TransactionType, UsageSummary,
};
pub use cached::{CacheConfig, CacheMetrics, GatewayCache};
pub use chat_log::{ChatLogQuery, ChatLogStats, ChatLogStore, SessionSummary, StatsGroupBy};
pub use encryption::{
    create_encryption_service, create_master_key_provider, DekStrategy, EncryptedData,
    EncryptionConfig, EncryptionError, EncryptionService, MasterKeySource,
};
pub use error::StorageError;
pub use feedback::{
    FeedbackHistoryQuery, FeedbackQuery, FeedbackStats, FeedbackStatsGroupBy, FeedbackStore,
};
pub use id::{gen_id, hash_key, IdPrefix};
pub use organization::OrganizationStore;
pub use pii_rule::PiiRuleStore;
pub use pool::{create_pool, health_check, DbPool};
pub use session_store::SessionStore;
pub use sso_config::SsoConfigStore;
pub use store::Store;
pub use webhook::{DeliveryStatus, WebhookEvent, WebhookStore};
pub use workspace::WorkspaceStore;

// Models: glob re-export acceptable for auto-generated types
pub use models::*;
