//! Audit log writers - database only.

use super::chain::AuditChainHasher;
use super::{AuditEvent, EventType};
use orthic_storage::{ChatLogChangeset, ChatLogStore, DbPool};
use orthic_telemetry::{error_, info_, warn_};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;

/// Maximum capacity for the audit event channel.
/// PERF (PERF-H001 fix): Bounded channel prevents memory exhaustion under high load.
/// 10,000 events at ~1KB each = ~10MB max memory usage.
const AUDIT_CHANNEL_CAPACITY: usize = 10_000;

/// Database writer - writes chat logs to PostgreSQL.
///
/// Uses async channel to send events to a background task.
/// Writes to `chat_logs` table (not `audit_logs`).
///
/// ## Backpressure
///
/// The channel is bounded to prevent memory exhaustion. If the channel is full
/// (database writer is slow), new events will be dropped with a warning log.
///
/// ## Chain Hashing
///
/// Each entry is hashed with SHA-256, incorporating the previous entry's hash
/// per workspace. This creates a tamper-evident chain: modifying any past
/// entry breaks the chain for all subsequent entries.
pub struct DatabaseWriter {
    sender: mpsc::Sender<AuditEvent>,
    /// Stored to keep the background task alive; read by `is_running()` in tests.
    #[cfg_attr(not(test), allow(dead_code))]
    writer_handle: Option<tokio::task::JoinHandle<()>>,
    /// Arc-shared with writer_task; read by `written_count()` in tests.
    #[cfg_attr(not(test), allow(dead_code))]
    written_count: Arc<AtomicU64>,
    /// Arc-shared with writer_task; read by `failed_count()` in tests.
    #[cfg_attr(not(test), allow(dead_code))]
    failed_count: Arc<AtomicU64>,
    dropped_count: AtomicU64,
}

impl DatabaseWriter {
    /// Create a new database writer.
    pub fn new(pool: DbPool) -> Self {
        // PERF (PERF-H001 fix): Use bounded channel to prevent memory exhaustion
        let (sender, receiver) = mpsc::channel(AUDIT_CHANNEL_CAPACITY);
        let store = ChatLogStore::new(pool);

        let written_count = Arc::new(AtomicU64::new(0));
        let failed_count = Arc::new(AtomicU64::new(0));

        // Spawn background task to write events
        let handle = tokio::spawn(Self::writer_task(
            store,
            receiver,
            written_count.clone(),
            failed_count.clone(),
        ));

        Self {
            sender,
            writer_handle: Some(handle),
            written_count,
            failed_count,
            dropped_count: AtomicU64::new(0),
        }
    }

    /// Check if the writer task is still running.
    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.writer_handle
            .as_ref()
            .is_some_and(|h| !h.is_finished())
    }

    /// Background task that writes events to database.
    ///
    /// Chain hashing happens here because the single-consumer channel
    /// guarantees sequential processing order.
    async fn writer_task(
        store: ChatLogStore,
        mut receiver: mpsc::Receiver<AuditEvent>,
        written_count: Arc<AtomicU64>,
        failed_count: Arc<AtomicU64>,
    ) {
        let chain_hasher = AuditChainHasher::new();

        while let Some(event) = receiver.recv().await {
            let (chain_hash, previous_hash) = chain_hasher.compute_hash(&event);
            let entry = Self::to_chat_log(&event, &chain_hash, &previous_hash);
            match store.insert(entry).await {
                Ok(_) => {
                    written_count.fetch_add(1, Ordering::Relaxed);
                }
                Err(e) => {
                    failed_count.fetch_add(1, Ordering::Relaxed);
                    error_!(
                        error = %e,
                        logid = %event.logid,
                        "failed to write chat log to database"
                    );
                }
            }
        }
        info_!("chat log database writer shutdown");
    }

    /// Convert AuditEvent to ChatLogChangeset, attaching chain hash fields.
    fn to_chat_log(event: &AuditEvent, chain_hash: &str, previous_hash: &str) -> ChatLogChangeset {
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
            .status(status)
            .chain_hash(Some(chain_hash.to_string()))
            .previous_hash(Some(previous_hash.to_string()));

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

        // Token statistics (cap at i32::MAX to prevent overflow)
        if let Some(tokens_in) = event.tokens_in {
            entry = entry.tokens_in(Some(tokens_in.min(i32::MAX as u32) as i32));
        }

        if let Some(tokens_out) = event.tokens_out {
            entry = entry.tokens_out(Some(tokens_out.min(i32::MAX as u32) as i32));
        }

        // Cost
        if let Some(cost) = event.cost_microcents {
            entry = entry.cost_microcents(Some(cost));
        }

        // Performance (cap at i32::MAX to prevent overflow)
        if let Some(latency) = event.latency_ms {
            entry = entry.latency_ms(Some(latency.min(i32::MAX as u64) as i32));
        }

        if let Some(ttft) = event.ttft_ms {
            entry = entry.ttft_ms(Some(ttft.min(i32::MAX as u32) as i32));
        }

        // Status
        if let Some(status_code) = event.status_code {
            // HTTP status codes (100-599) always fit in i16 (max 32767)
            entry = entry.status_code(Some(status_code.min(999) as i16));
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

        // Custom metadata — merge tool loop metrics into metadata JSON
        {
            let mut meta = event
                .metadata
                .clone()
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = meta.as_object_mut() {
                if let Some(iters) = event.tool_iterations {
                    obj.insert("_tool_iterations".into(), iters.into());
                }
                if let Some(calls) = event.tool_calls_count {
                    obj.insert("_tool_calls_count".into(), calls.into());
                }
                if let Some(errors) = event.tool_errors_count {
                    obj.insert("_tool_errors_count".into(), errors.into());
                }
                if let Some(latency) = event.tool_latency_ms {
                    obj.insert("_tool_latency_ms".into(), latency.into());
                }
            }
            if meta.as_object().is_some_and(|o| !o.is_empty()) {
                entry = entry.metadata(Some(meta));
            }
        }

        // Trace context
        if event.trace_id.is_some() {
            entry = entry.trace_id(event.trace_id.clone());
        }
        if event.span_id.is_some() {
            entry = entry.span_id(event.span_id.clone());
        }
        if event.parent_span_id.is_some() {
            entry = entry.parent_span_id(event.parent_span_id.clone());
        }
        if event.session_id.is_some() {
            entry = entry.session_id(event.session_id.clone());
        }
        if let Some(ref response_id) = event.response_id {
            entry = entry.response_id(Some(response_id.clone()));
        }
        if let Some(ref previous_response_id) = event.previous_response_id {
            entry = entry.previous_response_id(Some(previous_response_id.clone()));
        }

        entry
    }

    /// Get count of successfully written events.
    #[cfg(test)]
    pub fn written_count(&self) -> u64 {
        self.written_count.load(Ordering::Relaxed)
    }

    /// Get count of failed writes.
    #[cfg(test)]
    pub fn failed_count(&self) -> u64 {
        self.failed_count.load(Ordering::Relaxed)
    }

    /// Get count of dropped events due to channel backpressure.
    #[cfg(test)]
    pub fn dropped_count(&self) -> u64 {
        self.dropped_count.load(Ordering::Relaxed)
    }

    /// Write an audit event.
    ///
    /// Uses `try_send` to avoid blocking. If the channel is full, the event
    /// is dropped and a warning is logged.
    /// Note: written_count is incremented in the writer_task after successful DB insert,
    /// not here when queuing, so the metric reflects actual persistence.
    pub fn write(&self, event: &AuditEvent) -> std::io::Result<()> {
        // PERF (PERF-H001 fix): Use try_send to avoid blocking on full channel
        match self.sender.try_send(event.clone()) {
            Ok(()) => Ok(()),
            Err(mpsc::error::TrySendError::Full(_)) => {
                // Channel is full - drop event with warning
                self.dropped_count.fetch_add(1, Ordering::Relaxed);
                warn_!(
                    logid = %event.logid,
                    dropped_total = self.dropped_count.load(Ordering::Relaxed),
                    "audit channel full, event dropped - database writer may be slow"
                );
                Ok(()) // Don't fail the request due to audit backpressure
            }
            Err(mpsc::error::TrySendError::Closed(_)) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "audit database writer task died",
            )),
        }
    }
}
