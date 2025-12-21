//! Reliable audit logging with configurable delivery guarantees.
//!
//! # Write Modes
//!
//! - `best_effort`: Non-blocking, may drop events if buffer full (default)
//! - `guaranteed`: Blocks until event is persisted
//!
//! # Output Targets
//!
//! - `stdout`: Log via tracing (default)
//! - `file`: Append to file with optional fsync
//! - `database`: Write to database (TODO)

mod event;
mod logger;
mod writer;

pub use event::{AuditEvent, EventType};
pub use logger::AuditLogger;
pub use writer::{AuditWriter, DatabaseWriter, FileWriter, StdoutWriter};
