//! Audit logger - writes chat logs to database.
//!
//! Only supports database output for enterprise mode.

use super::writer::DatabaseWriter;
use super::AuditEvent;
use orthic_storage::DbPool;
use orthic_telemetry::{error_, info_, warn_};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Default buffer size for audit events.
const DEFAULT_BUFFER_SIZE: usize = 1000;

/// Default flush interval in milliseconds.
const DEFAULT_FLUSH_INTERVAL_MS: u64 = 1000;

/// Audit logger that writes to database.
///
/// Only database output is supported. Use `with_pool()` to create.
pub struct AuditLogger {
    sender: SyncSender<AuditEvent>,
    dropped_count: AtomicU64,
    written_count: AtomicU64,
    shutdown: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl AuditLogger {
    /// Create a new audit logger with database pool.
    ///
    /// This is the only way to create an audit logger.
    /// Chat logs are always written to database.
    pub fn with_pool(pool: DbPool) -> Self {
        let buffer_size = DEFAULT_BUFFER_SIZE;
        let (sender, receiver) = mpsc::sync_channel::<AuditEvent>(buffer_size);

        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();

        info_!("audit logger initialized with database writer");
        let writer = DatabaseWriter::new(pool);

        let flush_interval = Duration::from_millis(DEFAULT_FLUSH_INTERVAL_MS);
        let written_count = Arc::new(AtomicU64::new(0));
        let written_clone = written_count;

        // Background worker thread
        let worker = thread::spawn(move || {
            Self::worker_loop(
                receiver,
                writer,
                shutdown_clone,
                flush_interval,
                written_clone,
            );
        });

        Self {
            sender,
            dropped_count: AtomicU64::new(0),
            written_count: AtomicU64::new(0),
            shutdown,
            worker: Some(worker),
        }
    }

    /// Worker loop that processes events.
    fn worker_loop(
        receiver: Receiver<AuditEvent>,
        writer: DatabaseWriter,
        shutdown: Arc<AtomicBool>,
        flush_interval: Duration,
        written_count: Arc<AtomicU64>,
    ) {
        loop {
            // Check for shutdown
            if shutdown.load(Ordering::Relaxed) {
                // Drain remaining events
                while let Ok(event) = receiver.try_recv() {
                    if let Err(e) = writer.write(&event) {
                        error_!(error = %e, "audit write failed during shutdown");
                    } else {
                        written_count.fetch_add(1, Ordering::Relaxed);
                    }
                }
                info_!("audit worker shutdown complete");
                return;
            }

            // Try to receive with timeout
            match receiver.recv_timeout(flush_interval) {
                Ok(event) => {
                    if let Err(e) = writer.write(&event) {
                        error_!(error = %e, logid = %event.logid, "audit write failed");
                    } else {
                        written_count.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Timeout - continue loop
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    // Channel closed, exit
                    return;
                }
            }
        }
    }

    /// Log an audit event (best effort, non-blocking).
    pub fn log(&self, event: AuditEvent) {
        match self.sender.try_send(event) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                let count = self.dropped_count.fetch_add(1, Ordering::Relaxed) + 1;
                if count % 100 == 1 {
                    warn_!(dropped_count = count, "audit event dropped");
                }
            }
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    /// Get the count of dropped events.
    pub fn dropped_count(&self) -> u64 {
        self.dropped_count.load(Ordering::Relaxed)
    }

    /// Get the count of written events.
    pub fn written_count(&self) -> u64 {
        self.written_count.load(Ordering::Relaxed)
    }

    /// Graceful shutdown - flushes all pending events.
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            // Give the worker time to drain
            if let Err(e) = worker.join() {
                error_!("audit logger worker thread panicked: {:?}", e);
            }
        }
    }
}

impl Drop for AuditLogger {
    fn drop(&mut self) {
        self.shutdown();
    }
}
