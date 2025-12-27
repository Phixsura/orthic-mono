//! Reliable audit logger with guaranteed delivery option.

use super::writer::{AuditWriter, DatabaseWriter, FileWriter, StdoutWriter};
use super::AuditEvent;
use crate::config::{AuditConfig, AuditOutput, AuditWriteMode};
use orthic_storage::DbPool;
use orthic_telemetry::{error_, info_, warn_};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Audit logger with configurable write modes.
pub struct AuditLogger {
    sender: SyncSender<AuditEvent>,
    dropped_count: AtomicU64,
    written_count: AtomicU64,
    shutdown: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    write_mode: AuditWriteMode,
}

impl AuditLogger {
    /// Create a new audit logger with configuration.
    pub fn with_config(config: &AuditConfig) -> Self {
        Self::with_config_and_pool(config, None)
    }

    /// Create a new audit logger with configuration and optional database pool.
    pub fn with_config_and_pool(config: &AuditConfig, pool: Option<DbPool>) -> Self {
        let buffer_size = config.buffer_size;
        let (sender, receiver) = mpsc::sync_channel::<AuditEvent>(buffer_size);

        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();

        // Build writer based on config
        let writer: Box<dyn AuditWriter> = match &config.output {
            AuditOutput::Stdout => Box::new(StdoutWriter),
            AuditOutput::File => {
                let path = config
                    .file_path
                    .as_deref()
                    .unwrap_or("/var/log/airlock/audit.log");

                // For guaranteed mode, sync on every write
                let sync_on_write = config.write_mode == AuditWriteMode::Guaranteed;

                match FileWriter::new(path, sync_on_write) {
                    Ok(w) => Box::new(w),
                    Err(e) => {
                        error_!(error = %e, path = %path, "failed to open audit file, falling back to stdout");
                        Box::new(StdoutWriter)
                    }
                }
            }
            AuditOutput::Database => {
                if let Some(pool) = pool {
                    info_!("using database audit writer");
                    Box::new(DatabaseWriter::new(pool))
                } else {
                    warn_!("database audit output requires pool, using stdout");
                    Box::new(StdoutWriter)
                }
            }
        };

        let flush_interval = Duration::from_millis(config.flush_interval_ms);
        let written_count = Arc::new(AtomicU64::new(0));
        let written_clone = written_count.clone();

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
            write_mode: config.write_mode,
        }
    }

    /// Create a new audit logger with default configuration.
    pub fn new() -> Self {
        Self::with_config(&AuditConfig::default())
    }

    /// Worker loop that processes events.
    fn worker_loop(
        receiver: Receiver<AuditEvent>,
        writer: Box<dyn AuditWriter>,
        shutdown: Arc<AtomicBool>,
        flush_interval: Duration,
        written_count: Arc<AtomicU64>,
    ) {
        let mut last_flush = std::time::Instant::now();
        let mut pending = 0usize;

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
                if let Err(e) = writer.flush() {
                    error_!(error = %e, "audit flush failed during shutdown");
                }
                info_!("audit worker shutdown complete");
                return;
            }

            // Try to receive with timeout
            match receiver.recv_timeout(flush_interval) {
                Ok(event) => {
                    if let Err(e) = writer.write(&event) {
                        error_!(error = %e, request_id = %event.request_id, "audit write failed");
                    } else {
                        written_count.fetch_add(1, Ordering::Relaxed);
                        pending += 1;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Timeout - flush if we have pending writes
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    // Channel closed, exit
                    if let Err(e) = writer.flush() {
                        error_!(error = %e, "audit flush failed on disconnect");
                    }
                    return;
                }
            }

            // Periodic flush
            if last_flush.elapsed() >= flush_interval && pending > 0 {
                if let Err(e) = writer.flush() {
                    error_!(error = %e, "audit periodic flush failed");
                }
                last_flush = std::time::Instant::now();
                pending = 0;
            }
        }
    }

    /// Log an audit event.
    ///
    /// In best_effort mode: non-blocking, may drop if buffer full.
    /// In guaranteed mode: blocks until space available.
    pub fn log(&self, event: AuditEvent) {
        match self.write_mode {
            AuditWriteMode::BestEffort => self.log_best_effort(event),
            AuditWriteMode::Guaranteed => self.log_guaranteed(event),
        }
    }

    /// Best effort logging - non-blocking.
    fn log_best_effort(&self, event: AuditEvent) {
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

    /// Guaranteed logging - blocks until sent.
    fn log_guaranteed(&self, event: AuditEvent) {
        if let Err(e) = self.sender.send(event) {
            error_!(error = %e, "audit channel disconnected");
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
            let _ = worker.join();
        }
    }
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AuditLogger {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::EventType;

    #[test]
    fn test_best_effort_mode() {
        let config = AuditConfig {
            write_mode: AuditWriteMode::BestEffort,
            buffer_size: 10,
            ..Default::default()
        };
        let mut logger = AuditLogger::with_config(&config);

        for i in 0..5 {
            let event = AuditEvent::new(EventType::Request, format!("req-{}", i));
            logger.log(event);
        }

        // Give worker time to process
        std::thread::sleep(Duration::from_millis(100));

        assert_eq!(logger.dropped_count(), 0);
        logger.shutdown();
    }

    #[test]
    fn test_guaranteed_mode() {
        let config = AuditConfig {
            write_mode: AuditWriteMode::Guaranteed,
            buffer_size: 10,
            ..Default::default()
        };
        let mut logger = AuditLogger::with_config(&config);

        for i in 0..5 {
            let event = AuditEvent::new(EventType::Request, format!("req-{}", i));
            logger.log(event);
        }

        logger.shutdown();
        assert_eq!(logger.dropped_count(), 0);
    }
}
