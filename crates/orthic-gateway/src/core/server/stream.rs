//! Stream utilities for SSE response processing.
//!
//! Parses Server-Sent Events (SSE) to extract token usage and structured
//! content (text, tool calls, thinking) from streaming responses.

use super::super::hooks::Usage;
use orthic_providers::ContentBlock;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

/// Accumulates structured content from SSE deltas.
#[derive(Default)]
struct ContentAccumulator {
    text: String,
    thinking: String,
    tool_calls: Vec<ToolCallAccumulator>,
}

/// Accumulates a single tool call from streaming deltas.
#[derive(Default)]
struct ToolCallAccumulator {
    id: String,
    name: String,
    arguments: String,
}

/// Max accumulated content size (512KB).
const MAX_CONTENT_SIZE: usize = 512 * 1024;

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
    /// Accumulated structured content for session message storage.
    content_accumulator: Mutex<ContentAccumulator>,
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
            content_accumulator: Mutex::new(ContentAccumulator::default()),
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

    /// Process a chunk, extracting usage and structured content.
    pub fn process_chunk(&self, data: &[u8]) {
        self.touch();

        if let Some((input, output)) = parse_sse_usage(data) {
            self.set_usage(input, output);
        }
        self.accumulate_content(data);
        if is_stream_done(data) {
            self.mark_completed();
        }
    }

    /// Parse SSE deltas and accumulate text, tool calls, and thinking content.
    fn accumulate_content(&self, data: &[u8]) {
        let text = match std::str::from_utf8(data) {
            Ok(t) => t,
            Err(_) => return,
        };
        let mut acc = match self.content_accumulator.lock() {
            Ok(a) => a,
            Err(_) => return,
        };

        for line in text.lines() {
            let Some(json_str) = line.strip_prefix("data: ") else {
                continue;
            };
            if json_str == "[DONE]" {
                continue;
            }
            let Ok(json) = serde_json::from_str::<serde_json::Value>(json_str) else {
                continue;
            };

            // Text content: choices[0].delta.content
            if let Some(content) = json
                .pointer("/choices/0/delta/content")
                .and_then(|c| c.as_str())
            {
                if acc.text.len() < MAX_CONTENT_SIZE {
                    acc.text.push_str(content);
                }
            }

            // Thinking / reasoning: choices[0].delta.reasoning_content
            if let Some(rc) = json
                .pointer("/choices/0/delta/reasoning_content")
                .and_then(|c| c.as_str())
            {
                if acc.thinking.len() < MAX_CONTENT_SIZE {
                    acc.thinking.push_str(rc);
                }
            }

            // Tool calls: choices[0].delta.tool_calls[]
            if let Some(tool_calls) = json
                .pointer("/choices/0/delta/tool_calls")
                .and_then(|c| c.as_array())
            {
                for tc in tool_calls {
                    let index =
                        tc.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                    while acc.tool_calls.len() <= index {
                        acc.tool_calls.push(ToolCallAccumulator::default());
                    }
                    let slot = &mut acc.tool_calls[index];
                    if let Some(id) = tc.get("id").and_then(|i| i.as_str()) {
                        slot.id = id.to_string();
                    }
                    if let Some(name) =
                        tc.pointer("/function/name").and_then(|n| n.as_str())
                    {
                        slot.name = name.to_string();
                    }
                    if let Some(args) = tc
                        .pointer("/function/arguments")
                        .and_then(|a| a.as_str())
                    {
                        slot.arguments.push_str(args);
                    }
                }
            }
        }
    }

    /// Take accumulated content as structured ContentBlocks.
    ///
    /// Returns thinking, text, and tool_use blocks in natural order.
    pub fn take_content_blocks(&self) -> Vec<ContentBlock> {
        let acc = match self.content_accumulator.lock() {
            Ok(mut a) => std::mem::take(&mut *a),
            Err(_) => return vec![],
        };

        let mut blocks = Vec::new();

        // Thinking first (precedes text in most model outputs)
        if !acc.thinking.is_empty() {
            blocks.push(ContentBlock::Thinking {
                thinking: acc.thinking,
                signature: None,
                summary: None,
                redacted: false,
            });
        }

        if !acc.text.is_empty() {
            blocks.push(ContentBlock::Text {
                text: acc.text,
                cache_control: None,
                annotations: None,
            });
        }

        for tc in acc.tool_calls {
            if tc.id.is_empty() && tc.name.is_empty() {
                continue;
            }
            let input = serde_json::from_str(&tc.arguments)
                .unwrap_or(serde_json::Value::Object(Default::default()));
            blocks.push(ContentBlock::ToolUse {
                id: tc.id,
                name: tc.name,
                input,
            });
        }

        blocks
    }

    /// Take accumulated text content only (backward compat).
    pub fn take_content(&self) -> String {
        self.content_accumulator
            .lock()
            .map(|mut acc| std::mem::take(&mut acc.text))
            .unwrap_or_default()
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
            content_accumulator: Mutex::new(ContentAccumulator::default()),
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
    fn test_stream_tracker_text() {
        let tracker = StreamTracker::new();

        tracker.process_chunk(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n");
        assert!(!tracker.is_completed());
        assert_eq!(tracker.get_usage().input_tokens, 0);

        tracker
            .process_chunk(b"data: {\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":10}}\n\n");
        assert_eq!(tracker.get_usage().input_tokens, 5);
        assert_eq!(tracker.get_usage().output_tokens, 10);

        tracker.process_chunk(b"data: [DONE]\n\n");
        assert!(tracker.is_completed());

        let blocks = tracker.take_content_blocks();
        assert_eq!(blocks.len(), 1);
        assert!(matches!(&blocks[0], ContentBlock::Text { text, .. } if text == "Hi"));
    }

    #[test]
    fn test_stream_tracker_tool_calls() {
        let tracker = StreamTracker::new();

        // Initial tool call with id and name
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"get_weather\",\"arguments\":\"\"}}]}}]}\n\n",
        );
        // Argument chunks
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"loc\"}}]}}]}\n\n",
        );
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"ation\\\":\\\"SF\\\"}\"}}]}}]}\n\n",
        );
        tracker.process_chunk(b"data: [DONE]\n\n");

        let blocks = tracker.take_content_blocks();
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            ContentBlock::ToolUse { id, name, input } => {
                assert_eq!(id, "call_1");
                assert_eq!(name, "get_weather");
                assert_eq!(input, &serde_json::json!({"location": "SF"}));
            }
            _ => panic!("expected ToolUse block"),
        }
    }

    #[test]
    fn test_stream_tracker_thinking() {
        let tracker = StreamTracker::new();

        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Let me\"}}]}\n\n",
        );
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"reasoning_content\":\" think\"}}]}\n\n",
        );
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"content\":\"The answer is 42\"}}]}\n\n",
        );
        tracker.process_chunk(b"data: [DONE]\n\n");

        let blocks = tracker.take_content_blocks();
        assert_eq!(blocks.len(), 2);
        assert!(
            matches!(&blocks[0], ContentBlock::Thinking { thinking, .. } if thinking == "Let me think")
        );
        assert!(
            matches!(&blocks[1], ContentBlock::Text { text, .. } if text == "The answer is 42")
        );
    }

    #[test]
    fn test_stream_tracker_mixed() {
        let tracker = StreamTracker::new();

        // Thinking
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Analyzing...\"}}]}\n\n",
        );
        // Text
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"content\":\"Here's the result\"}}]}\n\n",
        );
        // Tool call
        tracker.process_chunk(
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"tc1\",\"type\":\"function\",\"function\":{\"name\":\"search\",\"arguments\":\"{\\\"q\\\":\\\"test\\\"}\"}}]}}]}\n\n",
        );
        tracker.process_chunk(b"data: [DONE]\n\n");

        let blocks = tracker.take_content_blocks();
        assert_eq!(blocks.len(), 3);
        assert!(matches!(&blocks[0], ContentBlock::Thinking { .. }));
        assert!(matches!(&blocks[1], ContentBlock::Text { .. }));
        assert!(matches!(&blocks[2], ContentBlock::ToolUse { .. }));
    }
}
