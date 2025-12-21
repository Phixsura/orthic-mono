//! Audit log writers.

use super::{AuditEvent, EventType};
use orthic_storage::{AuditStore, DbPool, AuditLogChangeset};
use orthic_telemetry::{error_, info_};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tokio::sync::mpsc;

/// Audit writer trait.
pub trait AuditWriter: Send + Sync {
    /// Write an audit event.
    fn write(&self, event: &AuditEvent) -> std::io::Result<()>;

    /// Flush any buffered data.
    fn flush(&self) -> std::io::Result<()>;
}

/// Stdout writer - logs to tracing.
pub struct StdoutWriter;

impl AuditWriter for StdoutWriter {
    fn write(&self, event: &AuditEvent) -> std::io::Result<()> {
        info_!(
            event_type = ?event.event_type,
            request_id = %event.request_id,
            tenant_id = ?event.tenant_id,
            model = ?event.model,
            provider = ?event.provider,
            latency_ms = ?event.latency_ms,
            tokens_in = ?event.tokens_in,
            tokens_out = ?event.tokens_out,
            error = ?event.error,
            "audit"
        );
        Ok(())
    }

    fn flush(&self) -> std::io::Result<()> {
        Ok(())
    }
}

/// File writer with buffered I/O and fsync.
pub struct FileWriter {
    writer: Mutex<BufWriter<File>>,
    sync_on_write: bool,
}

impl FileWriter {
    /// Create a new file writer.
    pub fn new(path: impl AsRef<Path>, sync_on_write: bool) -> std::io::Result<Self> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.as_ref())?;

        Ok(Self {
            writer: Mutex::new(BufWriter::with_capacity(64 * 1024, file)),
            sync_on_write,
        })
    }
}

impl AuditWriter for FileWriter {
    fn write(&self, event: &AuditEvent) -> std::io::Result<()> {
        let json = serde_json::to_string(event).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, e)
        })?;

        let mut writer = self.writer.lock().unwrap();
        writeln!(writer, "{}", json)?;

        if self.sync_on_write {
            writer.flush()?;
            writer.get_ref().sync_data()?;
        }

        Ok(())
    }

    fn flush(&self) -> std::io::Result<()> {
        let mut writer = self.writer.lock().unwrap();
        writer.flush()?;
        writer.get_ref().sync_data()?;
        Ok(())
    }
}

/// Database writer - writes audit events to PostgreSQL.
///
/// Uses async channel to send events to a background task.
pub struct DatabaseWriter {
    sender: mpsc::UnboundedSender<AuditEvent>,
    written_count: AtomicU64,
    failed_count: AtomicU64,
}

impl DatabaseWriter {
    /// Create a new database writer.
    pub fn new(pool: DbPool) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        let store = AuditStore::new(pool);

        // Spawn background task to write events
        tokio::spawn(Self::writer_task(store, receiver));

        Self {
            sender,
            written_count: AtomicU64::new(0),
            failed_count: AtomicU64::new(0),
        }
    }

    /// Background task that writes events to database.
    async fn writer_task(store: AuditStore, mut receiver: mpsc::UnboundedReceiver<AuditEvent>) {
        while let Some(event) = receiver.recv().await {
            let entry = Self::to_db_entry(&event);
            if let Err(e) = store.log(entry).await {
                error_!(
                    error = %e,
                    request_id = %event.request_id,
                    "failed to write audit log to database"
                );
            }
        }
        info_!("audit database writer shutdown");
    }

    /// Convert AuditEvent to AuditLogChangeset.
    fn to_db_entry(event: &AuditEvent) -> AuditLogChangeset {
        let action = match event.event_type {
            EventType::Request => "request",
            EventType::Response => "response",
            EventType::AuthSuccess => "auth.success",
            EventType::AuthFailure => "auth.failure",
            EventType::RateLimited => "rate_limited",
            EventType::QuotaExceeded => "quota_exceeded",
            EventType::ContentBlocked => "content_blocked",
            EventType::Error => "error",
        };

        let status = match event.event_type {
            EventType::AuthFailure | EventType::RateLimited
            | EventType::QuotaExceeded | EventType::ContentBlocked
            | EventType::Error => "failure",
            _ => "success",
        };

        // Build details JSON
        let details = serde_json::json!({
            "model": event.model,
            "provider": event.provider,
            "latency_ms": event.latency_ms,
            "tokens_in": event.tokens_in,
            "tokens_out": event.tokens_out,
            "status_code": event.status_code,
        });

        AuditLogChangeset::new()
            .actor_id(event.tenant_id.clone().unwrap_or_else(|| "anonymous".to_string()))
            .actor_type("api_key")
            .actor_ip(None)
            .organization_id(event.tenant_id.clone())
            .action(action)
            .resource_type("chat_completion")
            .resource_id(event.model.clone())
            .details(Some(details))
            .request_id(Some(event.request_id.clone()))
            .user_agent(None)
            .status(status)
            .error_message(event.error.clone())
    }

    /// Get count of successfully written events.
    pub fn written_count(&self) -> u64 {
        self.written_count.load(Ordering::Relaxed)
    }

    /// Get count of failed writes.
    pub fn failed_count(&self) -> u64 {
        self.failed_count.load(Ordering::Relaxed)
    }
}

impl AuditWriter for DatabaseWriter {
    fn write(&self, event: &AuditEvent) -> std::io::Result<()> {
        // Send to background task - unbounded channel never blocks
        if self.sender.send(event.clone()).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "audit database writer task died",
            ));
        }
        self.written_count.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn flush(&self) -> std::io::Result<()> {
        // Database writes are async, no sync flush available
        Ok(())
    }
}
