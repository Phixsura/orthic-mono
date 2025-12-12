//! Audit logging.

mod event;
mod logger;

pub use event::{AuditEvent, EventType};
pub use logger::AuditLogger;
