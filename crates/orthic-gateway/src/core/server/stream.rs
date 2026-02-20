//! Stream utilities for SSE response processing.
//!
//! Parses Server-Sent Events (SSE) to extract token usage from streaming responses.

use super::super::hooks::Usage;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

/// Shared state for tracking stream completion and usage.
///
/// Uses `Notify` to signal completion, allowing efficient waiting
/// instead of polling or fixed delays.
///
/// Supports idle timeout: the stream is considered timed out only if
/// no chunks are received for the specified duration (not total duration).
pub struct StreamTracker {
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    completed: AtomicBool,
    /// Timestamp of last chunk (millis since epoch).
    last_chunk_time: AtomicU64,
    /// Notifies waiters when stream completes.
    notify: Notify,
}

impl std::fmt::Debug for StreamTracker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamTracker")
            .field("input_tokens", &self.input_tokens)
            .field("output_tokens", &self.output_tokens)
            .field("completed", &self.completed)
            .finish()
    }
}

impl StreamTracker {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            input_tokens: AtomicI32::new(0),
            output_tokens: AtomicI32::new(0),
            completed: AtomicBool::new(false),
            last_chunk_time: AtomicU64::new(Self::now_millis()),
            notify: Notify::new(),
        })
    }

    /// Get current time in milliseconds.
    fn now_millis() -> u64 {
        use std::time::SystemTime;
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    /// Update last chunk timestamp.
    fn touch(&self) {
        self.last_chunk_time
            .store(Self::now_millis(), Ordering::SeqCst);
    }

    /// Get milliseconds since last chunk.
    fn idle_millis(&self) -> u64 {
        Self::now_millis().saturating_sub(self.last_chunk_time.load(Ordering::SeqCst))
    }

    /// Update usage from parsed SSE data.
    pub fn set_usage(&self, input: i32, output: i32) {
        self.input_tokens.store(input, Ordering::SeqCst);
        self.output_tokens.store(output, Ordering::SeqCst);
    }

    /// Mark stream as completed and notify waiters.
    pub fn mark_completed(&self) {
        self.completed.store(true, Ordering::SeqCst);
        self.notify.notify_one();
    }

    /// Get current usage.
    pub fn get_usage(&self) -> Usage {
        Usage {
            input_tokens: self.input_tokens.load(Ordering::SeqCst),
            output_tokens: self.output_tokens.load(Ordering::SeqCst),
            // Cache tokens from streaming are tracked via context extensions
            cached_input_tokens: None,
            cache_write_tokens: None,
        }
    }

    /// Check if stream is completed.
    pub fn is_completed(&self) -> bool {
        self.completed.load(Ordering::SeqCst)
    }

    /// Wait for stream completion with idle timeout.
    ///
    /// Uses idle timeout: waits as long as chunks keep arriving.
    /// Only times out if no chunks received for `idle_timeout` duration.
    ///
    /// Returns `true` if stream completed normally, `false` if idle timeout.
    pub async fn wait_for_completion(&self, idle_timeout: Duration) -> bool {
        let idle_timeout_ms = idle_timeout.as_millis() as u64;
        let check_interval = Duration::from_millis(500);

        loop {
            // Check if already completed
            if self.is_completed() {
                return true;
            }

            // Check idle timeout
            if self.idle_millis() > idle_timeout_ms {
                return false;
            }

            // Wait for notification or check interval
            let _ = tokio::time::timeout(check_interval, self.notify.notified()).await;
        }
    }

    /// Process a chunk, extracting usage if present.
    pub fn process_chunk(&self, data: &[u8]) {
        // Update activity timestamp
        self.touch();

        if let Some((input, output)) = parse_sse_usage(data) {
            self.set_usage(input, output);
        }
        if is_stream_done(data) {
            self.mark_completed();
        }
    }
}

impl Default for StreamTracker {
    fn default() -> Self {
        Self {
            input_tokens: AtomicI32::new(0),
            output_tokens: AtomicI32::new(0),
            completed: AtomicBool::new(false),
            last_chunk_time: AtomicU64::new(Self::now_millis()),
            notify: Notify::new(),
        }
    }
}

/// SSE stream chunk for parsing usage data.
#[derive(Debug, Deserialize)]
struct StreamChunk {
    #[serde(default)]
    usage: Option<StreamChunkUsage>,
}

#[derive(Debug, Deserialize)]
struct StreamChunkUsage {
    prompt_tokens: Option<u32>,
    completion_tokens: Option<u32>,
}

/// Parse SSE data to extract usage information.
/// OpenAI/compatible APIs send usage in the final chunk before `[DONE]`.
pub fn parse_sse_usage(data: &[u8]) -> Option<(i32, i32)> {
    let text = std::str::from_utf8(data).ok()?;

    for line in text.lines() {
        if let Some(json_str) = line.strip_prefix("data: ") {
            if json_str == "[DONE]" {
                continue;
            }

            if let Ok(chunk) = serde_json::from_str::<StreamChunk>(json_str) {
                if let Some(usage) = chunk.usage {
                    let input = usage.prompt_tokens.unwrap_or(0) as i32;
                    let output = usage.completion_tokens.unwrap_or(0) as i32;
                    if input > 0 || output > 0 {
                        return Some((input, output));
                    }
                }
            }
        }
    }

    None
}

/// Check if SSE data contains `[DONE]` marker.
pub fn is_stream_done(data: &[u8]) -> bool {
    if let Ok(text) = std::str::from_utf8(data) {
        text.contains("data: [DONE]")
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_sse_usage() {
        let data =
            b"data: {\"id\":\"1\",\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":20}}\n\n";
        let result = parse_sse_usage(data);
        assert_eq!(result, Some((10, 20)));
    }

    #[test]
    fn test_parse_sse_no_usage() {
        let data = b"data: {\"id\":\"1\",\"choices\":[{\"delta\":{\"content\":\"hello\"}}]}\n\n";
        let result = parse_sse_usage(data);
        assert_eq!(result, None);
    }

    #[test]
    fn test_is_stream_done() {
        assert!(is_stream_done(b"data: [DONE]\n\n"));
        assert!(!is_stream_done(b"data: {\"id\":\"1\"}\n\n"));
    }

    #[test]
    fn test_stream_tracker() {
        let tracker = StreamTracker::new();

        // Process chunk with content only
        tracker.process_chunk(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n");
        assert!(!tracker.is_completed());
        assert_eq!(tracker.get_usage().input_tokens, 0);

        // Process chunk with usage
        tracker
            .process_chunk(b"data: {\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":10}}\n\n");
        assert_eq!(tracker.get_usage().input_tokens, 5);
        assert_eq!(tracker.get_usage().output_tokens, 10);

        // Process done marker
        tracker.process_chunk(b"data: [DONE]\n\n");
        assert!(tracker.is_completed());
    }
}
