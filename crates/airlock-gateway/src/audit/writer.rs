//! Audit log writers.

use super::{AuditEvent, EventType};
use orthic_storage::{ChatLogChangeset, ChatLogStore, DbPool};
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

        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        writeln!(writer, "{}", json)?;

        if self.sync_on_write {
            writer.flush()?;
            writer.get_ref().sync_data()?;
        }

        Ok(())
    }

    fn flush(&self) -> std::io::Result<()> {
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        writer.flush()?;
        writer.get_ref().sync_data()?;
        Ok(())
    }
}

/// Database writer - writes chat logs to PostgreSQL.
///
/// Uses async channel to send events to a background task.
/// Writes to `chat_logs` table (not `audit_logs`).
pub struct DatabaseWriter {
    sender: mpsc::UnboundedSender<AuditEvent>,
    written_count: AtomicU64,
    failed_count: AtomicU64,
}

impl DatabaseWriter {
    /// Create a new database writer.
    pub fn new(pool: DbPool) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        let store = ChatLogStore::new(pool);

        // Spawn background task to write events
        tokio::spawn(Self::writer_task(store, receiver));

        Self {
            sender,
            written_count: AtomicU64::new(0),
            failed_count: AtomicU64::new(0),
        }
    }

    /// Background task that writes events to database.
    async fn writer_task(
        store: ChatLogStore,
        mut receiver: mpsc::UnboundedReceiver<AuditEvent>,
    ) {
        while let Some(event) = receiver.recv().await {
            let entry = Self::to_chat_log(&event);
            if let Err(e) = store.insert(entry).await {
                error_!(
                    error = %e,
                    request_id = %event.request_id,
                    "failed to write chat log to database"
                );
            }
        }
        info_!("chat log database writer shutdown");
    }

    /// Convert AuditEvent to ChatLogChangeset.
    fn to_chat_log(event: &AuditEvent) -> ChatLogChangeset {
        let status = match event.event_type {
            EventType::Request | EventType::Response | EventType::AuthSuccess => "success",
            EventType::AuthFailure => "auth_failure",
            EventType::RateLimited => "rate_limited",
            EventType::QuotaExceeded => "quota_exceeded",
            EventType::ContentBlocked => "blocked",
            EventType::Error => "error",
        };

        let mut entry = ChatLogChangeset::new()
            .request_id(&event.request_id)
            .status(status);

        // Set optional fields
        if let Some(ref tenant_id) = event.tenant_id {
            entry = entry.api_key_id(Some(tenant_id.clone()));
        }

        if let Some(ref model) = event.model {
            entry = entry.model(Some(model.clone()));
        }

        if let Some(ref provider) = event.provider {
            entry = entry.provider(Some(provider.clone()));
        }

        if let Some(latency) = event.latency_ms {
            entry = entry.latency_ms(Some(latency as i32));
        }

        if let Some(tokens_in) = event.tokens_in {
            entry = entry.tokens_in(Some(tokens_in as i32));
        }

        if let Some(tokens_out) = event.tokens_out {
            entry = entry.tokens_out(Some(tokens_out as i32));
        }

        if let Some(status_code) = event.status_code {
            entry = entry.status_code(Some(status_code as i32));
        }

        if let Some(ref error) = event.error {
            entry = entry.error_message(Some(error.clone()));
        }

        entry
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
