//! Audit logger with bounded channel to prevent memory exhaustion.

use super::AuditEvent;
use orthic_telemetry::{info_, warn_};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};

/// Channel capacity for audit events.
const CHANNEL_CAPACITY: usize = 1000;

/// Audit logger with bounded channel.
pub struct AuditLogger {
    sender: SyncSender<AuditEvent>,
    dropped_count: AtomicU64,
}

impl AuditLogger {
    pub fn new() -> Self {
        // Use sync_channel with bounded capacity to prevent memory exhaustion
        let (sender, receiver) = mpsc::sync_channel::<AuditEvent>(CHANNEL_CAPACITY);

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

        Self {
            sender,
            dropped_count: AtomicU64::new(0),
        }
    }

    /// Log an audit event. Uses try_send to avoid blocking.
    /// If the channel is full, the event is dropped and counted.
    pub fn log(&self, event: AuditEvent) {
        match self.sender.try_send(event) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                let count = self.dropped_count.fetch_add(1, Ordering::Relaxed) + 1;
                // Log every 100 dropped events to avoid log spam
                if count % 100 == 1 {
                    warn_!(
                        dropped_count = count,
                        "audit event dropped due to full channel"
                    );
                }
            }
            Err(TrySendError::Disconnected(_)) => {
                // Channel closed, ignore
            }
        }
    }

    /// Get the count of dropped events.
    pub fn dropped_count(&self) -> u64 {
        self.dropped_count.load(Ordering::Relaxed)
    }
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new()
    }
}
