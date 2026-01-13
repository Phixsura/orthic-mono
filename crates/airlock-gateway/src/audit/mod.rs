//! Audit logging - writes chat logs to database.
//!
//! Only supports database output for enterprise mode.
//! Chat logs are written to PostgreSQL `chat_logs` table.

mod event;
mod logger;
mod writer;

pub use event::{AuditEvent, EventType};
pub use logger::AuditLogger;
pub use writer::DatabaseWriter;
