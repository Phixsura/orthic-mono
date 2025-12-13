//! Audit logger.

use super::AuditEvent;
use orthic_telemetry::info_;
use std::sync::mpsc::{self, Sender};

/// Audit logger.
pub struct AuditLogger {
    sender: Sender<AuditEvent>,
}

impl AuditLogger {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel::<AuditEvent>();

        // Background logging thread
        std::thread::spawn(move || {
            for event in receiver {
                // TODO: write to storage (file, database, etc.)
                info_!(
                    event_type = ?event.event_type,
                    request_id = %event.request_id,
                    tenant_id = ?event.tenant_id,
                    model = ?event.model,
                    latency_ms = ?event.latency_ms,
                    "audit"
                );
            }
        });

        Self { sender }
    }

    pub fn log(&self, event: AuditEvent) {
        let _ = self.sender.send(event);
    }
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new()
    }
}
