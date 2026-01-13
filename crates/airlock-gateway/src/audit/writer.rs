//! Audit log writers - database only.

use super::{AuditEvent, EventType};
use orthic_storage::{ChatLogChangeset, ChatLogStore, DbPool};
use orthic_telemetry::{error_, info_};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc;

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
    async fn writer_task(store: ChatLogStore, mut receiver: mpsc::UnboundedReceiver<AuditEvent>) {
        while let Some(event) = receiver.recv().await {
            let entry = Self::to_chat_log(&event);
            if let Err(e) = store.insert(entry).await {
                error_!(
                    error = %e,
                    logid = %event.logid,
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
            .logid(&event.logid)
            .status(status);

        // Identity fields
        if let Some(ref api_key_id) = event.api_key_id {
            entry = entry.api_key_id(Some(api_key_id.clone()));
        }

        if let Some(ref organization_id) = event.organization_id {
            entry = entry.organization_id(Some(organization_id.clone()));
        }

        if let Some(ref workspace_id) = event.workspace_id {
            entry = entry.workspace_id(Some(workspace_id.clone()));
        }

        if let Some(ref route_id) = event.route_id {
            entry = entry.route_id(Some(route_id.clone()));
        }

        // Request information
        if let Some(ref model) = event.model {
            entry = entry.model(Some(model.clone()));
        }

        if let Some(ref provider) = event.provider {
            entry = entry.provider(Some(provider.clone()));
        }

        if let Some(ref provider_id) = event.provider_id {
            entry = entry.provider_id(Some(provider_id.clone()));
        }

        if let Some(is_streaming) = event.is_streaming {
            entry = entry.is_streaming(Some(is_streaming));
        }

        // Request/Response content
        if let Some(ref prompt) = event.prompt_content {
            entry = entry.prompt_content(Some(prompt.clone()));
        }

        if let Some(ref response) = event.response_content {
            entry = entry.response_content(Some(response.clone()));
        }

        // Tools used - convert to JSON
        if let Some(ref tools) = event.tools_used {
            if let Ok(json) = serde_json::to_value(tools) {
                entry = entry.tools_used(Some(json));
            }
        }

        // Fallback information
        if let Some(fallback_used) = event.fallback_used {
            entry = entry.fallback_used(Some(fallback_used));
        }

        if let Some(ref fallback_from) = event.fallback_from_route_id {
            entry = entry.fallback_from_route_id(Some(fallback_from.clone()));
        }

        // Token statistics
        if let Some(tokens_in) = event.tokens_in {
            entry = entry.tokens_in(Some(tokens_in as i32));
        }

        if let Some(tokens_out) = event.tokens_out {
            entry = entry.tokens_out(Some(tokens_out as i32));
        }

        // Cost
        if let Some(cost) = event.cost_microcents {
            entry = entry.cost_microcents(Some(cost));
        }

        // Performance
        if let Some(latency) = event.latency_ms {
            entry = entry.latency_ms(Some(latency as i32));
        }

        if let Some(ttft) = event.ttft_ms {
            entry = entry.ttft_ms(Some(ttft as i32));
        }

        // Status
        if let Some(status_code) = event.status_code {
            entry = entry.status_code(Some(status_code as i16));
        }

        if let Some(ref error) = event.error {
            entry = entry.error_message(Some(error.clone()));
        }

        // Risk information
        if let Some(ref risk_level) = event.risk_level {
            entry = entry.risk_level(Some(risk_level.clone()));
        }

        if let Some(ref risk_types) = event.risk_types {
            entry = entry.risk_types(Some(risk_types.clone()));
        }

        entry
    }

    /// Get count of successfully written events.
    #[allow(dead_code)]
    pub fn written_count(&self) -> u64 {
        self.written_count.load(Ordering::Relaxed)
    }

    /// Get count of failed writes.
    #[allow(dead_code)]
    pub fn failed_count(&self) -> u64 {
        self.failed_count.load(Ordering::Relaxed)
    }

    /// Write an audit event.
    pub fn write(&self, event: &AuditEvent) -> std::io::Result<()> {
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
}
