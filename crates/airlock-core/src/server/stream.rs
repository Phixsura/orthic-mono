//! Stream utilities for SSE response processing.
//!
//! Parses Server-Sent Events (SSE) to extract token usage from streaming responses.

use crate::hooks::Usage;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

/// Shared state for tracking stream completion and usage.
#[derive(Debug)]
pub struct StreamTracker {
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    completed: AtomicBool,
}

impl StreamTracker {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            input_tokens: AtomicI32::new(0),
            output_tokens: AtomicI32::new(0),
            completed: AtomicBool::new(false),
        })
    }

    /// Update usage from parsed SSE data.
    pub fn set_usage(&self, input: i32, output: i32) {
        self.input_tokens.store(input, Ordering::SeqCst);
        self.output_tokens.store(output, Ordering::SeqCst);
    }

    /// Mark stream as completed.
    pub fn mark_completed(&self) {
        self.completed.store(true, Ordering::SeqCst);
    }

    /// Get current usage.
    pub fn get_usage(&self) -> Usage {
        Usage {
            input_tokens: self.input_tokens.load(Ordering::SeqCst),
            output_tokens: self.output_tokens.load(Ordering::SeqCst),
        }
    }

    /// Check if stream is completed.
    pub fn is_completed(&self) -> bool {
        self.completed.load(Ordering::SeqCst)
    }

    /// Process a chunk, extracting usage if present.
    pub fn process_chunk(&self, data: &[u8]) {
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
