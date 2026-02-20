//! Audit logging - writes chat logs to database.
//!
//! Only supports database output for enterprise mode.
//! Chat logs are written to PostgreSQL `chat_logs` table.
//!
//! ## Chain Hashing
//!
//! Each audit entry is SHA-256 hashed with the previous entry's hash,
//! forming a tamper-evident chain per workspace. See [`chain`] module.

pub mod chain;
mod event;
mod logger;
mod writer;

pub use chain::{AuditChainEntry, AuditChainHasher, ChainVerifyResult, GENESIS_HASH};
pub use event::{AuditEvent, EventType};
pub use logger::AuditLogger;
pub use writer::DatabaseWriter;
