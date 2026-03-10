//! SSE stream format conversion.
//!
//! Converts OpenAI Chat Completions SSE chunks into Responses API,
//! Anthropic Messages, or Orthic Native SSE events. OpenAI format passes
//! through unchanged.

use bytes::Bytes;
use serde::Deserialize;
use serde_json::Value;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// StreamFormatter — stateful SSE converter
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Format-aware SSE stream converter.
///
/// Wraps state needed to produce proper event sequences for each format.
/// OpenAI passthrough is stateless; Responses, Native, and Anthropic need tracking.
pub enum StreamFormatter {
    /// Pass through OpenAI SSE unchanged.
    OpenAI,
    /// Convert to Responses API SSE events.
    Responses(ResponsesState),
    /// Convert to Orthic Native (Anthropic-style) SSE events.
    Native(NativeState),
    /// Convert to Anthropic Messages SSE events.
    Anthropic(AnthropicState),
}

/// State for Responses API SSE conversion.
pub struct ResponsesState {
    response_id: String,
    model: String,
    started: bool,
    item_index: u32,
    text_buffer: String,
    reasoning_buffer: String,
}

/// State for Orthic Native (Anthropic-style) SSE conversion.
pub struct NativeState {
    message_id: String,
    model: String,
    started: bool,
    block_index: u32,
    block_started: bool,
    /// Track current block type to detect thinking→text transitions.
    block_type: Option<BlockType>,
    /// Whether message_stop has already been emitted (prevents duplicate on [DONE]).
    finished: bool,
}

/// State for Anthropic Messages SSE output conversion.
pub struct AnthropicState {
    message_id: String,
    model: String,
    started: bool,
    block_index: u32,
    block_started: bool,
    /// Track current block type to detect thinking→text transitions.
    block_type: Option<BlockType>,
    /// Whether finish_reason has already emitted message_delta + message_stop.
    finished: bool,
}

/// Block type being streamed, used to detect type transitions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockType {
    Thinking,
    Text,
    ToolUse,
}

/// Parsed OpenAI SSE delta for conversion.
#[derive(Deserialize, Default)]
struct OpenAIDelta {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<DeltaChoice>,
    #[serde(default)]
    usage: Option<DeltaUsage>,
}

#[derive(Deserialize, Default)]
struct DeltaChoice {
    #[serde(default)]
    delta: Option<DeltaContent>,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize, Default)]
struct DeltaContent {
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    content: Option<String>,
    /// Thinking / reasoning content (Anthropic thinking, OpenAI o-series reasoning).
    #[serde(default)]
    reasoning_content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<DeltaToolCall>>,
}

#[derive(Deserialize, Default)]
struct DeltaToolCall {
    #[serde(default)]
    #[allow(dead_code)]
    index: Option<u32>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<DeltaFunction>,
}

#[derive(Deserialize, Default)]
struct DeltaFunction {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

#[derive(Deserialize, Default)]
struct DeltaUsage {
    #[serde(default)]
    prompt_tokens: Option<u32>,
    #[serde(default)]
    completion_tokens: Option<u32>,
}

impl StreamFormatter {
    /// Create a formatter for OpenAI passthrough (no conversion).
    pub fn openai() -> Self {
        Self::OpenAI
    }

    pub fn responses(model: &str) -> Self {
        Self::Responses(ResponsesState {
            response_id: format!("resp_{}", uuid_short()),
            model: model.to_string(),
            started: false,
            item_index: 0,
            text_buffer: String::new(),
            reasoning_buffer: String::new(),
        })
    }

    pub fn native(model: &str) -> Self {
        Self::Native(NativeState {
            message_id: format!("msg_{}", uuid_short()),
            model: model.to_string(),
            started: false,
            block_index: 0,
            block_started: false,
            block_type: None,
            finished: false,
        })
    }

    pub fn anthropic(model: &str) -> Self {
        Self::Anthropic(AnthropicState {
            message_id: format!("msg_{}", uuid_short()),
            model: model.to_string(),
            started: false,
            block_index: 0,
            block_started: false,
            block_type: None,
            finished: false,
        })
    }

    /// Convert OpenAI SSE bytes to the target format.
    ///
    /// May return more bytes than input (e.g., initial events prepended).
    /// The input should be raw SSE data: `data: {...}\n\n` lines.
    pub fn convert(&mut self, chunk: &[u8]) -> Bytes {
        match self {
            Self::OpenAI => Bytes::copy_from_slice(chunk),
            Self::Responses(state) => convert_to_responses(state, chunk),
            Self::Native(state) => convert_to_native(state, chunk),
            Self::Anthropic(state) => convert_to_anthropic(state, chunk),
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// SSE line buffer — prevents data loss from TCP chunk splitting
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Buffers partial SSE lines across TCP chunks.
///
/// TCP does not guarantee that chunk boundaries align with SSE event boundaries.
/// This buffer accumulates data until complete lines are available,
/// then yields only full lines to the converter. The remainder is held
/// for the next chunk.
///
/// Buffer size is capped at 4 MB to prevent unbounded memory growth
/// from malicious or misbehaving upstream servers.
pub struct SseLineBuffer {
    buf: String,
}

/// Maximum SSE line buffer size (4 MB).
const MAX_SSE_BUFFER_SIZE: usize = 4 * 1024 * 1024;

impl Default for SseLineBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl SseLineBuffer {
    pub fn new() -> Self {
        Self { buf: String::new() }
    }

    /// Feed a raw chunk and return only complete lines (terminated by `\n`).
    ///
    /// Any trailing incomplete line is buffered for the next call.
    /// Returns `None` if there are no complete lines yet.
    /// If the buffer exceeds `MAX_SSE_BUFFER_SIZE`, it is flushed as-is
    /// to prevent unbounded memory growth.
    pub fn feed(&mut self, chunk: &[u8]) -> Option<Vec<u8>> {
        let text = match std::str::from_utf8(chunk) {
            Ok(t) => t,
            Err(_) => {
                // Flush any buffered partial line along with the raw chunk
                // to avoid leaving stale state that corrupts subsequent feeds.
                let mut flushed = std::mem::take(&mut self.buf).into_bytes();
                flushed.extend_from_slice(chunk);
                return Some(flushed);
            }
        };
        self.buf.push_str(text);

        // Safety valve: if buffer exceeds limit, flush everything
        if self.buf.len() > MAX_SSE_BUFFER_SIZE {
            let flushed = std::mem::take(&mut self.buf);
            return Some(flushed.into_bytes());
        }

        // Find the last newline — everything before it is complete lines
        if let Some(pos) = self.buf.rfind('\n') {
            let complete = self.buf[..=pos].to_string();
            let remainder = self.buf[pos + 1..].to_string();
            self.buf = remainder;
            Some(complete.into_bytes())
        } else {
            // No complete line yet
            None
        }
    }
}

/// Generate a short pseudo-unique ID.
/// Combines timestamp with an atomic counter to avoid collisions
/// when multiple IDs are generated within the same nanosecond.
fn uuid_short() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::SystemTime;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let ts = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:04x}", ts & 0xFFFFFFFFFFFF, seq & 0xFFFF)
}

/// Format a named SSE event: `event: {name}\ndata: {json}\n\n`
fn sse_event(event_name: &str, data: &Value) -> String {
    format!(
        "event: {}\ndata: {}\n\n",
        event_name,
        serde_json::to_string(data).unwrap_or_else(|_| "{}".to_string())
    )
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Responses API conversion
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

fn convert_to_responses(state: &mut ResponsesState, chunk: &[u8]) -> Bytes {
    let text = match std::str::from_utf8(chunk) {
        Ok(t) => t,
        Err(_) => return Bytes::copy_from_slice(chunk),
    };

    let mut output = String::new();
    let mut processed = false; // Track whether we handled any data lines

    for line in text.lines() {
        let json_str = match line.strip_prefix("data: ") {
            Some(s) => s,
            None => continue,
        };

        if json_str == "[DONE]" {
            // Responses API doesn't use [DONE]; response.completed is the terminal event
            processed = true;
            continue;
        }

        let delta: OpenAIDelta = match serde_json::from_str(json_str) {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Capture model/id from first chunk
        if let Some(id) = &delta.id {
            if state.response_id.starts_with("resp_") {
                let stripped = id
                    .strip_prefix("chatcmpl-")
                    .or_else(|| id.strip_prefix("chatcmpl"))
                    .unwrap_or(id);
                state.response_id = format!("resp_{stripped}");
            }
        }
        if let Some(m) = &delta.model {
            state.model = m.clone();
        }

        // Emit response.created on first real chunk
        if !state.started {
            state.started = true;
            output.push_str(&sse_event(
                "response.created",
                &serde_json::json!({
                    "id": state.response_id,
                    "object": "response",
                    "model": state.model,
                    "status": "in_progress",
                }),
            ));
        }

        let choice = match delta.choices.first() {
            Some(c) => c,
            None => {
                // Usage-only chunk (no choices)
                if let Some(usage) = &delta.usage {
                    output.push_str(&responses_completed(state, usage));
                }
                continue;
            }
        };

        let delta_content = choice.delta.as_ref();

        // Role event → output_item.added
        if let Some(dc) = delta_content {
            if dc.role.is_some() {
                output.push_str(&sse_event(
                    "response.output_item.added",
                    &serde_json::json!({
                        "type": "message",
                        "role": "assistant",
                        "status": "in_progress",
                    }),
                ));
                state.item_index += 1;
            }
        }

        // Reasoning / thinking content delta
        if let Some(dc) = delta_content {
            if let Some(rc) = &dc.reasoning_content {
                if !rc.is_empty() {
                    state.reasoning_buffer.push_str(rc);
                    output.push_str(&sse_event(
                        "response.reasoning.delta",
                        &serde_json::json!({
                            "type": "reasoning",
                            "text": rc,
                        }),
                    ));
                }
            }
        }

        // Text content delta
        if let Some(dc) = delta_content {
            if let Some(text) = &dc.content {
                if !text.is_empty() {
                    // Flush reasoning buffer on thinking→text transition
                    if !state.reasoning_buffer.is_empty() {
                        output.push_str(&sse_event(
                            "response.reasoning.done",
                            &serde_json::json!({
                                "type": "reasoning",
                                "text": state.reasoning_buffer,
                            }),
                        ));
                        state.reasoning_buffer.clear();
                    }

                    state.text_buffer.push_str(text);
                    output.push_str(&sse_event(
                        "response.output_text.delta",
                        &serde_json::json!({
                            "type": "output_text",
                            "text": text,
                        }),
                    ));
                }
            }
        }

        // Tool call delta
        if let Some(dc) = delta_content {
            if let Some(tool_calls) = &dc.tool_calls {
                for tc in tool_calls {
                    // First chunk with id → output_item.added for function_call
                    if let Some(id) = &tc.id {
                        let name = tc
                            .function
                            .as_ref()
                            .and_then(|f| f.name.as_deref())
                            .unwrap_or("");
                        output.push_str(&sse_event(
                            "response.output_item.added",
                            &serde_json::json!({
                                "type": "function_call",
                                "id": id,
                                "call_id": id,
                                "name": name,
                                "status": "in_progress",
                            }),
                        ));
                        state.item_index += 1;
                    }
                    // Arguments delta
                    if let Some(f) = &tc.function {
                        if let Some(args) = &f.arguments {
                            if !args.is_empty() {
                                output.push_str(&sse_event(
                                    "response.function_call_arguments.delta",
                                    &serde_json::json!({
                                        "delta": args,
                                    }),
                                ));
                            }
                        }
                    }
                }
            }
        }

        // Finish reason → completed
        if let Some(reason) = &choice.finish_reason {
            // Flush reasoning buffer if still open
            if !state.reasoning_buffer.is_empty() {
                output.push_str(&sse_event(
                    "response.reasoning.done",
                    &serde_json::json!({
                        "type": "reasoning",
                        "text": state.reasoning_buffer,
                    }),
                ));
                state.reasoning_buffer.clear();
            }

            // Emit output_text.done if we have buffered text
            if !state.text_buffer.is_empty() {
                output.push_str(&sse_event(
                    "response.output_text.done",
                    &serde_json::json!({
                        "type": "output_text",
                        "text": state.text_buffer,
                    }),
                ));
                output.push_str(&sse_event(
                    "response.output_item.done",
                    &serde_json::json!({
                        "type": "message",
                        "role": "assistant",
                        "status": "completed",
                    }),
                ));
                state.text_buffer.clear();
            }

            let status = match reason.as_str() {
                "stop" | "tool_calls" => "completed",
                "length" => "incomplete",
                "content_filter" | "error" => "failed",
                _ => "completed",
            };

            // If usage is in same chunk, include it
            if let Some(usage) = &delta.usage {
                output.push_str(&sse_event(
                    "response.completed",
                    &serde_json::json!({
                        "id": state.response_id,
                        "object": "response",
                        "model": state.model,
                        "status": status,
                        "usage": {
                            "input_tokens": usage.prompt_tokens.unwrap_or(0),
                            "output_tokens": usage.completion_tokens.unwrap_or(0),
                            "total_tokens": usage.prompt_tokens.unwrap_or(0) + usage.completion_tokens.unwrap_or(0),
                        },
                    }),
                ));
            } else {
                output.push_str(&sse_event(
                    "response.completed",
                    &serde_json::json!({
                        "id": state.response_id,
                        "object": "response",
                        "model": state.model,
                        "status": status,
                    }),
                ));
            }
        }
    }

    if output.is_empty() {
        if processed {
            // Lines were handled (e.g., [DONE] skipped) — return empty
            Bytes::new()
        } else {
            Bytes::copy_from_slice(chunk)
        }
    } else {
        Bytes::from(output)
    }
}

/// Build response.completed event from usage-only chunk.
fn responses_completed(state: &ResponsesState, usage: &DeltaUsage) -> String {
    sse_event(
        "response.completed",
        &serde_json::json!({
            "id": state.response_id,
            "object": "response",
            "model": state.model,
            "status": "completed",
            "usage": {
                "input_tokens": usage.prompt_tokens.unwrap_or(0),
                "output_tokens": usage.completion_tokens.unwrap_or(0),
                "total_tokens": usage.prompt_tokens.unwrap_or(0) + usage.completion_tokens.unwrap_or(0),
            },
        }),
    )
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Orthic Native (Anthropic-style) conversion
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

fn convert_to_native(state: &mut NativeState, chunk: &[u8]) -> Bytes {
    let text = match std::str::from_utf8(chunk) {
        Ok(t) => t,
        Err(_) => return Bytes::copy_from_slice(chunk),
    };

    let mut output = String::new();

    for line in text.lines() {
        let json_str = match line.strip_prefix("data: ") {
            Some(s) => s,
            None => continue,
        };

        if json_str == "[DONE]" {
            if !state.finished {
                // Close any open block before message_stop
                if state.block_started {
                    output.push_str(&sse_event(
                        "content_block_stop",
                        &serde_json::json!({
                            "type": "content_block_stop",
                            "index": state.block_index,
                        }),
                    ));
                    state.block_started = false;
                }
                output.push_str(&sse_event(
                    "message_delta",
                    &serde_json::json!({
                        "type": "message_delta",
                        "delta": {"stop_reason": "end_turn"},
                    }),
                ));
                output.push_str(&sse_event(
                    "message_stop",
                    &serde_json::json!({"type": "message_stop"}),
                ));
                state.finished = true;
            }
            continue;
        }

        let delta: OpenAIDelta = match serde_json::from_str(json_str) {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Capture model/id
        if let Some(m) = &delta.model {
            state.model = m.clone();
        }
        if let Some(id) = &delta.id {
            state.message_id = id.clone();
        }

        // Emit message_start on first chunk
        if !state.started {
            state.started = true;
            output.push_str(&sse_event(
                "message_start",
                &serde_json::json!({
                    "type": "message_start",
                    "message": {
                        "id": state.message_id,
                        "type": "message",
                        "role": "assistant",
                        "model": state.model,
                        "content": [],
                    },
                }),
            ));
        }

        let choice = match delta.choices.first() {
            Some(c) => c,
            None => continue,
        };

        let delta_content = choice.delta.as_ref();

        // Thinking / reasoning content delta
        if let Some(dc) = delta_content {
            if let Some(rc) = &dc.reasoning_content {
                if !rc.is_empty() {
                    // Close previous block if type differs (text→thinking transition)
                    if state.block_started && state.block_type != Some(BlockType::Thinking) {
                        output.push_str(&sse_event(
                            "content_block_stop",
                            &serde_json::json!({
                                "type": "content_block_stop",
                                "index": state.block_index,
                            }),
                        ));
                        state.block_index += 1;
                        state.block_started = false;
                    }

                    if !state.block_started {
                        state.block_started = true;
                        state.block_type = Some(BlockType::Thinking);
                        output.push_str(&sse_event(
                            "content_block_start",
                            &serde_json::json!({
                                "type": "content_block_start",
                                "index": state.block_index,
                                "content_block": {"type": "thinking", "thinking": ""},
                            }),
                        ));
                    }

                    output.push_str(&sse_event(
                        "content_block_delta",
                        &serde_json::json!({
                            "type": "content_block_delta",
                            "index": state.block_index,
                            "delta": {"type": "thinking_delta", "thinking": rc},
                        }),
                    ));
                }
            }
        }

        // Text content delta
        if let Some(dc) = delta_content {
            if let Some(content_text) = &dc.content {
                if !content_text.is_empty() {
                    // Close previous block if type differs (thinking→text transition)
                    if state.block_started && state.block_type != Some(BlockType::Text) {
                        output.push_str(&sse_event(
                            "content_block_stop",
                            &serde_json::json!({
                                "type": "content_block_stop",
                                "index": state.block_index,
                            }),
                        ));
                        state.block_index += 1;
                        state.block_started = false;
                    }

                    if !state.block_started {
                        state.block_started = true;
                        state.block_type = Some(BlockType::Text);
                        output.push_str(&sse_event(
                            "content_block_start",
                            &serde_json::json!({
                                "type": "content_block_start",
                                "index": state.block_index,
                                "content_block": {"type": "text", "text": ""},
                            }),
                        ));
                    }

                    output.push_str(&sse_event(
                        "content_block_delta",
                        &serde_json::json!({
                            "type": "content_block_delta",
                            "index": state.block_index,
                            "delta": {"type": "text_delta", "text": content_text},
                        }),
                    ));
                }
            }
        }

        // Tool call delta
        if let Some(dc) = delta_content {
            if let Some(tool_calls) = &dc.tool_calls {
                for tc in tool_calls {
                    if tc.id.is_some() {
                        // Close previous block if open
                        if state.block_started {
                            output.push_str(&sse_event(
                                "content_block_stop",
                                &serde_json::json!({
                                    "type": "content_block_stop",
                                    "index": state.block_index,
                                }),
                            ));
                            state.block_index += 1;
                            state.block_started = false;
                        }

                        // Start tool_use block
                        let name = tc
                            .function
                            .as_ref()
                            .and_then(|f| f.name.as_deref())
                            .unwrap_or("");
                        output.push_str(&sse_event(
                            "content_block_start",
                            &serde_json::json!({
                                "type": "content_block_start",
                                "index": state.block_index,
                                "content_block": {
                                    "type": "tool_use",
                                    "id": tc.id,
                                    "name": name,
                                    "input": {},
                                },
                            }),
                        ));
                        state.block_started = true;
                        state.block_type = Some(BlockType::ToolUse);
                    }

                    // Arguments delta → input_json_delta
                    if let Some(f) = &tc.function {
                        if let Some(args) = &f.arguments {
                            if !args.is_empty() {
                                output.push_str(&sse_event(
                                    "content_block_delta",
                                    &serde_json::json!({
                                        "type": "content_block_delta",
                                        "index": state.block_index,
                                        "delta": {"type": "input_json_delta", "partial_json": args},
                                    }),
                                ));
                            }
                        }
                    }
                }
            }
        }

        // Finish reason
        if let Some(reason) = &choice.finish_reason {
            // Close current block
            if state.block_started {
                output.push_str(&sse_event(
                    "content_block_stop",
                    &serde_json::json!({
                        "type": "content_block_stop",
                        "index": state.block_index,
                    }),
                ));
                state.block_started = false;
            }

            let stop_reason = match reason.as_str() {
                "stop" => "end_turn",
                "length" => "max_tokens",
                "tool_calls" => "tool_use",
                "content_filter" => "content_filter",
                "error" => "error",
                _ => "end_turn",
            };

            let mut delta_json = serde_json::json!({
                "type": "message_delta",
                "delta": {"stop_reason": stop_reason},
            });

            if let Some(usage) = &delta.usage {
                delta_json["usage"] = serde_json::json!({
                    "input_tokens": usage.prompt_tokens.unwrap_or(0),
                    "output_tokens": usage.completion_tokens.unwrap_or(0),
                });
            }

            output.push_str(&sse_event("message_delta", &delta_json));
            output.push_str(&sse_event(
                "message_stop",
                &serde_json::json!({"type": "message_stop"}),
            ));
            state.finished = true;
        }
    }

    if output.is_empty() {
        Bytes::copy_from_slice(chunk)
    } else {
        Bytes::from(output)
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Responses SSE → OpenAI SSE conversion (inbound from provider)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Convert Responses API SSE bytes to OpenAI-compatible SSE bytes.
///
/// Used by ResponsesApi adapter's chat_stream() to normalize upstream events
/// so StreamTracker and existing pipeline continue to work.
///
/// Input format: `event: {name}\ndata: {json}\n\n` pairs
/// Output format: `data: {json}\n\n` lines (OpenAI SSE)
pub fn convert_responses_sse_to_openai(bytes: &[u8], model: &str) -> Bytes {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Bytes::copy_from_slice(bytes),
    };

    let mut output = String::new();
    let mut current_event = String::new();

    for line in text.lines() {
        if let Some(event_name) = line.strip_prefix("event: ") {
            current_event = event_name.to_string();
        } else if let Some(data) = line.strip_prefix("data: ") {
            if let Some(chunk) = responses_event_to_openai(&current_event, data, model) {
                output.push_str("data: ");
                output.push_str(&chunk);
                output.push_str("\n\n");
            }
            // response.completed → also emit [DONE]
            if current_event == "response.completed" {
                output.push_str("data: [DONE]\n\n");
            }
            current_event.clear();
        }
    }

    if output.is_empty() {
        Bytes::copy_from_slice(bytes)
    } else {
        Bytes::from(output)
    }
}

/// Map a single Responses SSE event → OpenAI SSE JSON string.
fn responses_event_to_openai(event_type: &str, data: &str, model: &str) -> Option<String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    match event_type {
        "response.created" => {
            // Emit role assignment chunk
            let chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {"role": "assistant"}, "finish_reason": null}],
            });
            serde_json::to_string(&chunk).ok()
        }
        "response.output_text.delta" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let text = parsed.get("text")?.as_str()?;
            let chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {"content": text}, "finish_reason": null}],
            });
            serde_json::to_string(&chunk).ok()
        }
        "response.reasoning.delta" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let text = parsed.get("text").and_then(|t| t.as_str()).unwrap_or("");
            let chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {"reasoning_content": text}, "finish_reason": null}],
            });
            serde_json::to_string(&chunk).ok()
        }
        "response.function_call_arguments.delta" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let args = parsed.get("delta").and_then(|d| d.as_str()).unwrap_or("");
            // Use output_index from event data for tool_call index
            let idx = parsed
                .get("output_index")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {"tool_calls": [{"index": idx, "function": {"arguments": args}}]}, "finish_reason": null}],
            });
            serde_json::to_string(&chunk).ok()
        }
        "response.output_item.added" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let item = parsed.get("item").unwrap_or(&parsed);
            let item_type = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
            if item_type == "function_call" {
                let call_id = item
                    .get("call_id")
                    .or_else(|| item.get("id"))
                    .and_then(|i| i.as_str())
                    .unwrap_or("");
                let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("");
                // Use output_index from event envelope for tool_call index
                let idx = parsed
                    .get("output_index")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let chunk = serde_json::json!({
                    "id": "chatcmpl-stream",
                    "object": "chat.completion.chunk",
                    "created": now,
                    "model": model,
                    "choices": [{"index": 0, "delta": {"tool_calls": [{"index": idx, "id": call_id, "type": "function", "function": {"name": name, "arguments": ""}}]}, "finish_reason": null}],
                });
                serde_json::to_string(&chunk).ok()
            } else {
                None
            }
        }
        "response.completed" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let status = parsed
                .get("status")
                .and_then(|s| s.as_str())
                .unwrap_or("completed");
            let finish_reason = match status {
                "completed" => "stop",
                "incomplete" => "length",
                "failed" => "error",
                _ => "stop",
            };

            let usage = parsed.get("usage").map(|u| {
                let input = u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
                let output = u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
                serde_json::json!({
                    "prompt_tokens": input,
                    "completion_tokens": output,
                    "total_tokens": input + output,
                })
            });

            let mut chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {}, "finish_reason": finish_reason}],
            });
            if let Some(u) = usage {
                chunk["usage"] = u;
            }
            serde_json::to_string(&chunk).ok()
        }
        // Other events (output_item.added, output_text.done, etc.) → skip
        _ => None,
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Gemini SSE → OpenAI SSE conversion (inbound from provider)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Convert Gemini streaming SSE bytes to OpenAI-compatible SSE bytes.
///
/// Gemini streams full response objects per chunk (not deltas like OpenAI).
/// Each `data: {json}` line is a complete Gemini generateContent response.
///
/// Input format: `data: {json}\n\n` lines
/// Output format: `data: {json}\n\n` lines (OpenAI SSE)
pub fn convert_gemini_sse_to_openai(bytes: &[u8], model: &str) -> Bytes {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Bytes::copy_from_slice(bytes),
    };

    let mut output = String::new();

    for line in text.lines() {
        let json_str = match line.strip_prefix("data: ") {
            Some(s) => s.trim(),
            None => continue,
        };

        if json_str.is_empty() || json_str == "[DONE]" {
            continue;
        }

        let chunk: GeminiStreamChunk = match serde_json::from_str(json_str) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if let Some(converted) = gemini_chunk_to_openai(&chunk, model) {
            output.push_str(&converted);
        }
    }

    if output.is_empty() {
        Bytes::copy_from_slice(bytes)
    } else {
        Bytes::from(output)
    }
}

// ── Gemini stream deserialization types ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiStreamChunk {
    #[serde(default)]
    candidates: Option<Vec<GeminiStreamCandidate>>,
    #[serde(default)]
    usage_metadata: Option<GeminiStreamUsage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiStreamCandidate {
    #[serde(default)]
    content: Option<GeminiStreamContent>,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct GeminiStreamContent {
    #[serde(default)]
    parts: Option<Vec<GeminiStreamPart>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiStreamPart {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    thought: Option<bool>,
    #[serde(default)]
    function_call: Option<GeminiStreamFunctionCall>,
}

#[derive(Deserialize)]
struct GeminiStreamFunctionCall {
    name: String,
    #[serde(default)]
    args: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiStreamUsage {
    #[serde(default)]
    prompt_token_count: Option<u32>,
    #[serde(default)]
    candidates_token_count: Option<u32>,
}

/// Convert a single parsed Gemini chunk → one or more OpenAI SSE data lines.
///
/// Handles three cases:
/// 1. Content chunks (candidates with text/function_call parts)
/// 2. Finish chunks (candidate with finish_reason, possibly with usage)
/// 3. Usage-only chunks (no candidates, just usage_metadata)
fn gemini_chunk_to_openai(chunk: &GeminiStreamChunk, model: &str) -> Option<String> {
    let candidate = chunk.candidates.as_ref().and_then(|c| c.first());

    // Nothing useful in this chunk
    if candidate.is_none() && chunk.usage_metadata.is_none() {
        return None;
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut output = String::new();

    if let Some(candidate) = candidate {
        // Process content parts
        if let Some(ref content) = candidate.content {
            if let Some(ref parts) = content.parts {
                for (part_idx, part) in parts.iter().enumerate() {
                    if let Some(ref text) = part.text {
                        // Gemini thought parts → reasoning_content
                        let is_thought = part.thought.unwrap_or(false);
                        let delta_field = if is_thought {
                            "reasoning_content"
                        } else {
                            "content"
                        };
                        let delta = serde_json::json!({
                            "id": "chatcmpl-gemini",
                            "object": "chat.completion.chunk",
                            "created": now,
                            "model": model,
                            "choices": [{"index": 0, "delta": {delta_field: text}, "finish_reason": null}]
                        });
                        output.push_str("data: ");
                        output.push_str(&serde_json::to_string(&delta).unwrap_or_default());
                        output.push_str("\n\n");
                    }

                    if let Some(ref fc) = part.function_call {
                        let call_id = format!("call_{}", uuid_short());
                        let args = fc
                            .args
                            .as_ref()
                            .map(|a| a.to_string())
                            .unwrap_or_else(|| "{}".to_string());
                        let delta = serde_json::json!({
                            "id": "chatcmpl-gemini",
                            "object": "chat.completion.chunk",
                            "created": now,
                            "model": model,
                            "choices": [{"index": 0, "delta": {
                                "tool_calls": [{"index": part_idx, "id": call_id, "type": "function",
                                    "function": {"name": fc.name, "arguments": args}}]
                            }, "finish_reason": null}]
                        });
                        output.push_str("data: ");
                        output.push_str(&serde_json::to_string(&delta).unwrap_or_default());
                        output.push_str("\n\n");
                    }
                }
            }
        }

        // Handle finish reason
        if let Some(ref reason) = candidate.finish_reason {
            let finish = match reason.as_str() {
                "STOP" => "stop",
                "MAX_TOKENS" => "length",
                "FUNCTION_CALL" => "tool_calls",
                "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" => {
                    "content_filter"
                }
                _ => "stop",
            };

            let mut finish_chunk = serde_json::json!({
                "id": "chatcmpl-gemini",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {}, "finish_reason": finish}]
            });

            if let Some(ref usage) = chunk.usage_metadata {
                let prompt = usage.prompt_token_count.unwrap_or(0);
                let completion = usage.candidates_token_count.unwrap_or(0);
                finish_chunk["usage"] = serde_json::json!({
                    "prompt_tokens": prompt,
                    "completion_tokens": completion,
                    "total_tokens": prompt + completion,
                });
            }

            output.push_str("data: ");
            output.push_str(&serde_json::to_string(&finish_chunk).unwrap_or_default());
            output.push_str("\n\n");
            output.push_str("data: [DONE]\n\n");
        }
    } else if let Some(ref usage) = chunk.usage_metadata {
        // Usage-only chunk (no candidates) — Gemini sometimes sends usage
        // data in a separate final chunk. Emit as an OpenAI usage chunk.
        let prompt = usage.prompt_token_count.unwrap_or(0);
        let completion = usage.candidates_token_count.unwrap_or(0);
        let usage_chunk = serde_json::json!({
            "id": "chatcmpl-gemini",
            "object": "chat.completion.chunk",
            "created": now,
            "model": model,
            "choices": [],
            "usage": {
                "prompt_tokens": prompt,
                "completion_tokens": completion,
                "total_tokens": prompt + completion,
            }
        });
        output.push_str("data: ");
        output.push_str(&serde_json::to_string(&usage_chunk).unwrap_or_default());
        output.push_str("\n\n");
    }

    if output.is_empty() {
        None
    } else {
        Some(output)
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Anthropic SSE → OpenAI SSE conversion (inbound from provider)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Convert Anthropic Messages SSE bytes to OpenAI-compatible SSE bytes.
///
/// Used by DynamicForwarder and sidecar proxy when upstream is an Anthropic
/// provider. Normalizes to OpenAI SSE so StreamTracker can parse usage.
///
/// Anthropic SSE uses named events (`event: {name}\ndata: {json}\n\n`).
/// Output format: `data: {json}\n\n` lines (OpenAI SSE).
pub fn convert_anthropic_sse_to_openai(bytes: &[u8], model: &str) -> Bytes {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Bytes::copy_from_slice(bytes),
    };

    let mut output = String::new();
    let mut current_event = String::new();

    for line in text.lines() {
        if let Some(event_name) = line.strip_prefix("event: ") {
            current_event = event_name.to_string();
        } else if let Some(data) = line.strip_prefix("data: ") {
            if let Some(chunk) = anthropic_event_to_openai(&current_event, data, model) {
                output.push_str("data: ");
                output.push_str(&chunk);
                output.push_str("\n\n");
            }
            if current_event == "message_stop" {
                output.push_str("data: [DONE]\n\n");
            }
            current_event.clear();
        }
    }

    if output.is_empty() {
        Bytes::copy_from_slice(bytes)
    } else {
        Bytes::from(output)
    }
}

/// Map a single Anthropic SSE event → OpenAI SSE JSON string.
fn anthropic_event_to_openai(event_type: &str, data: &str, model: &str) -> Option<String> {
    let now = now_epoch();

    match event_type {
        "message_start" => {
            // Extract input_tokens from message_start for usage tracking
            let parsed: Value = serde_json::from_str(data).ok()?;
            let input_tokens = parsed
                .pointer("/message/usage/input_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let msg_model = parsed
                .pointer("/message/model")
                .and_then(|v| v.as_str())
                .unwrap_or(model);

            let chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": msg_model,
                "choices": [{"index": 0, "delta": {"role": "assistant"}, "finish_reason": null}],
                "usage": {"prompt_tokens": input_tokens, "completion_tokens": 0, "total_tokens": input_tokens},
            });
            serde_json::to_string(&chunk).ok()
        }
        "content_block_delta" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let delta = parsed.get("delta")?;
            let delta_type = delta.get("type")?.as_str()?;

            match delta_type {
                "text_delta" => {
                    let text = delta.get("text")?.as_str()?;
                    let chunk = serde_json::json!({
                        "id": "chatcmpl-stream",
                        "object": "chat.completion.chunk",
                        "created": now,
                        "model": model,
                        "choices": [{"index": 0, "delta": {"content": text}, "finish_reason": null}],
                    });
                    serde_json::to_string(&chunk).ok()
                }
                "input_json_delta" => {
                    let json = delta.get("partial_json")?.as_str()?;
                    // Use Anthropic's block index for parallel tool call support.
                    // Note: this uses the Anthropic content array index (which includes
                    // text/thinking blocks), not a tool-call-only index. This means
                    // indices may have gaps (e.g., 2,3 instead of 0,1 when thinking
                    // blocks precede tool calls). OpenAI clients accumulate correctly
                    // because start and delta events share the same index per tool call.
                    let block_idx = parsed.get("index").and_then(|v| v.as_u64()).unwrap_or(0);
                    let chunk = serde_json::json!({
                        "id": "chatcmpl-stream",
                        "object": "chat.completion.chunk",
                        "created": now,
                        "model": model,
                        "choices": [{"index": 0, "delta": {
                            "tool_calls": [{"index": block_idx, "function": {"arguments": json}}]
                        }, "finish_reason": null}],
                    });
                    serde_json::to_string(&chunk).ok()
                }
                "thinking_delta" => {
                    // Map thinking → reasoning_content for OpenAI-compatible clients
                    let thinking = delta.get("thinking")?.as_str()?;
                    let chunk = serde_json::json!({
                        "id": "chatcmpl-stream",
                        "object": "chat.completion.chunk",
                        "created": now,
                        "model": model,
                        "choices": [{"index": 0, "delta": {"reasoning_content": thinking}, "finish_reason": null}],
                    });
                    serde_json::to_string(&chunk).ok()
                }
                _ => None,
            }
        }
        "content_block_start" => {
            // Emit tool_call start if this is a tool_use block
            let parsed: Value = serde_json::from_str(data).ok()?;
            let block = parsed.get("content_block")?;
            let block_type = block.get("type")?.as_str()?;

            if block_type == "tool_use" {
                let id = block.get("id")?.as_str()?;
                let name = block.get("name").and_then(|v| v.as_str()).unwrap_or("");
                // Use Anthropic's block index as tool_call index (see note above
                // in input_json_delta about index gaps with thinking blocks).
                let block_idx = parsed.get("index").and_then(|v| v.as_u64()).unwrap_or(0);
                let chunk = serde_json::json!({
                    "id": "chatcmpl-stream",
                    "object": "chat.completion.chunk",
                    "created": now,
                    "model": model,
                    "choices": [{"index": 0, "delta": {
                        "tool_calls": [{"index": block_idx, "id": id, "type": "function",
                            "function": {"name": name, "arguments": ""}}]
                    }, "finish_reason": null}],
                });
                serde_json::to_string(&chunk).ok()
            } else {
                None
            }
        }
        "message_delta" => {
            let parsed: Value = serde_json::from_str(data).ok()?;
            let stop_reason = parsed
                .pointer("/delta/stop_reason")
                .and_then(|v| v.as_str())
                .unwrap_or("end_turn");

            let finish_reason = match stop_reason {
                "end_turn" | "stop_sequence" => "stop",
                "max_tokens" => "length",
                "tool_use" => "tool_calls",
                "content_filter" => "content_filter",
                _ => "stop",
            };

            let input_tokens = parsed
                .pointer("/usage/input_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let output_tokens = parsed
                .pointer("/usage/output_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            let chunk = serde_json::json!({
                "id": "chatcmpl-stream",
                "object": "chat.completion.chunk",
                "created": now,
                "model": model,
                "choices": [{"index": 0, "delta": {}, "finish_reason": finish_reason}],
                "usage": {"prompt_tokens": input_tokens, "completion_tokens": output_tokens, "total_tokens": input_tokens + output_tokens},
            });
            serde_json::to_string(&chunk).ok()
        }
        // ping, content_block_stop, message_stop → no OpenAI equivalent (message_stop handled by caller)
        _ => None,
    }
}

fn now_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Anthropic Messages SSE output conversion (OpenAI → Anthropic)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

fn convert_to_anthropic(state: &mut AnthropicState, chunk: &[u8]) -> Bytes {
    let text = match std::str::from_utf8(chunk) {
        Ok(t) => t,
        Err(_) => return Bytes::copy_from_slice(chunk),
    };

    let mut output = String::new();

    for line in text.lines() {
        let json_str = match line.strip_prefix("data: ") {
            Some(s) => s,
            None => continue,
        };

        if json_str == "[DONE]" {
            // Close current block if open
            if state.block_started {
                output.push_str(&sse_event(
                    "content_block_stop",
                    &serde_json::json!({
                        "type": "content_block_stop",
                        "index": state.block_index,
                    }),
                ));
                state.block_started = false;
            }
            // Only emit message_stop if finish_reason hasn't already done so
            if !state.finished {
                output.push_str(&sse_event(
                    "message_delta",
                    &serde_json::json!({
                        "type": "message_delta",
                        "delta": {"stop_reason": "end_turn"},
                    }),
                ));
                output.push_str(&sse_event(
                    "message_stop",
                    &serde_json::json!({"type": "message_stop"}),
                ));
            }
            continue;
        }

        let delta: OpenAIDelta = match serde_json::from_str(json_str) {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Capture model/id
        if let Some(m) = &delta.model {
            state.model = m.clone();
        }
        if let Some(id) = &delta.id {
            state.message_id = id.clone();
        }

        // Emit message_start on first chunk
        if !state.started {
            state.started = true;
            output.push_str(&sse_event(
                "message_start",
                &serde_json::json!({
                    "type": "message_start",
                    "message": {
                        "id": state.message_id,
                        "type": "message",
                        "role": "assistant",
                        "model": state.model,
                        "content": [],
                        "usage": {"input_tokens": 0, "output_tokens": 0},
                    },
                }),
            ));
        }

        let choice = match delta.choices.first() {
            Some(c) => c,
            None => {
                // Usage-only chunk — emit message_delta with usage
                if let Some(usage) = &delta.usage {
                    output.push_str(&sse_event(
                        "message_delta",
                        &serde_json::json!({
                            "type": "message_delta",
                            "delta": {},
                            "usage": {
                                "output_tokens": usage.completion_tokens.unwrap_or(0),
                            },
                        }),
                    ));
                }
                continue;
            }
        };

        let delta_content = choice.delta.as_ref();

        // Thinking / reasoning content delta
        if let Some(dc) = delta_content {
            if let Some(rc) = &dc.reasoning_content {
                if !rc.is_empty() {
                    // Close previous block if type differs
                    if state.block_started && state.block_type != Some(BlockType::Thinking) {
                        output.push_str(&sse_event(
                            "content_block_stop",
                            &serde_json::json!({
                                "type": "content_block_stop",
                                "index": state.block_index,
                            }),
                        ));
                        state.block_index += 1;
                        state.block_started = false;
                    }

                    if !state.block_started {
                        state.block_started = true;
                        state.block_type = Some(BlockType::Thinking);
                        output.push_str(&sse_event(
                            "content_block_start",
                            &serde_json::json!({
                                "type": "content_block_start",
                                "index": state.block_index,
                                "content_block": {"type": "thinking", "thinking": ""},
                            }),
                        ));
                    }

                    output.push_str(&sse_event(
                        "content_block_delta",
                        &serde_json::json!({
                            "type": "content_block_delta",
                            "index": state.block_index,
                            "delta": {"type": "thinking_delta", "thinking": rc},
                        }),
                    ));
                }
            }
        }

        // Text content delta
        if let Some(dc) = delta_content {
            if let Some(content_text) = &dc.content {
                if !content_text.is_empty() {
                    // Close previous block if type differs (thinking→text transition)
                    if state.block_started && state.block_type != Some(BlockType::Text) {
                        output.push_str(&sse_event(
                            "content_block_stop",
                            &serde_json::json!({
                                "type": "content_block_stop",
                                "index": state.block_index,
                            }),
                        ));
                        state.block_index += 1;
                        state.block_started = false;
                    }

                    if !state.block_started {
                        state.block_started = true;
                        state.block_type = Some(BlockType::Text);
                        output.push_str(&sse_event(
                            "content_block_start",
                            &serde_json::json!({
                                "type": "content_block_start",
                                "index": state.block_index,
                                "content_block": {"type": "text", "text": ""},
                            }),
                        ));
                    }

                    output.push_str(&sse_event(
                        "content_block_delta",
                        &serde_json::json!({
                            "type": "content_block_delta",
                            "index": state.block_index,
                            "delta": {"type": "text_delta", "text": content_text},
                        }),
                    ));
                }
            }
        }

        // Tool call delta
        if let Some(dc) = delta_content {
            if let Some(tool_calls) = &dc.tool_calls {
                for tc in tool_calls {
                    if tc.id.is_some() {
                        if state.block_started {
                            output.push_str(&sse_event(
                                "content_block_stop",
                                &serde_json::json!({
                                    "type": "content_block_stop",
                                    "index": state.block_index,
                                }),
                            ));
                            state.block_index += 1;
                            state.block_started = false;
                        }

                        let name = tc
                            .function
                            .as_ref()
                            .and_then(|f| f.name.as_deref())
                            .unwrap_or("");
                        output.push_str(&sse_event(
                            "content_block_start",
                            &serde_json::json!({
                                "type": "content_block_start",
                                "index": state.block_index,
                                "content_block": {
                                    "type": "tool_use",
                                    "id": tc.id,
                                    "name": name,
                                    "input": {},
                                },
                            }),
                        ));
                        state.block_started = true;
                        state.block_type = Some(BlockType::ToolUse);
                    }

                    if let Some(f) = &tc.function {
                        if let Some(args) = &f.arguments {
                            if !args.is_empty() {
                                output.push_str(&sse_event(
                                    "content_block_delta",
                                    &serde_json::json!({
                                        "type": "content_block_delta",
                                        "index": state.block_index,
                                        "delta": {"type": "input_json_delta", "partial_json": args},
                                    }),
                                ));
                            }
                        }
                    }
                }
            }
        }

        // Finish reason
        if let Some(reason) = &choice.finish_reason {
            if state.block_started {
                output.push_str(&sse_event(
                    "content_block_stop",
                    &serde_json::json!({
                        "type": "content_block_stop",
                        "index": state.block_index,
                    }),
                ));
                state.block_started = false;
            }

            let stop_reason = match reason.as_str() {
                "stop" => "end_turn",
                "length" => "max_tokens",
                "tool_calls" => "tool_use",
                "content_filter" => "content_filter",
                "error" => "error",
                _ => "end_turn",
            };

            let mut delta_json = serde_json::json!({
                "type": "message_delta",
                "delta": {"stop_reason": stop_reason},
            });

            if let Some(usage) = &delta.usage {
                delta_json["usage"] = serde_json::json!({
                    "output_tokens": usage.completion_tokens.unwrap_or(0),
                });
            }

            output.push_str(&sse_event("message_delta", &delta_json));
            output.push_str(&sse_event(
                "message_stop",
                &serde_json::json!({"type": "message_stop"}),
            ));
            state.finished = true;
        }
    }

    if output.is_empty() {
        Bytes::copy_from_slice(chunk)
    } else {
        Bytes::from(output)
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Tests
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openai_passthrough() {
        let mut fmt = StreamFormatter::openai();
        let input = b"data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n";
        let output = fmt.convert(input);
        assert_eq!(output.as_ref(), input);
    }

    #[test]
    fn test_responses_initial_event() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let input =
            b"data: {\"id\":\"chatcmpl-1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        let output = fmt.convert(input);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: response.created"));
        assert!(text.contains("\"status\":\"in_progress\""));
        assert!(text.contains("event: response.output_item.added"));
        assert!(text.contains("\"type\":\"message\""));
    }

    #[test]
    fn test_responses_text_delta() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        // First: role event
        let role_chunk =
            b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(role_chunk);

        // Then: text delta
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\n";
        let output = fmt.convert(text_chunk);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: response.output_text.delta"));
        assert!(text.contains("\"text\":\"Hello\""));
    }

    #[test]
    fn test_responses_finish() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        // Start
        let start =
            b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Text
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n";
        fmt.convert(text_chunk);

        // Finish with usage
        let finish = b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5}}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: response.output_text.done"));
        assert!(text.contains("event: response.output_item.done"));
        assert!(text.contains("event: response.completed"));
        assert!(text.contains("\"status\":\"completed\""));
        assert!(text.contains("\"input_tokens\":10"));
    }

    #[test]
    fn test_responses_done_skipped() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let start =
            b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        let done = b"data: [DONE]\n\n";
        let output = fmt.convert(done);
        // [DONE] should be dropped entirely in Responses format
        assert!(output.is_empty());
    }

    #[test]
    fn test_native_initial_event() {
        let mut fmt = StreamFormatter::native("claude-sonnet-4");
        let input = b"data: {\"id\":\"chatcmpl-1\",\"model\":\"claude-sonnet-4\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        let output = fmt.convert(input);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: message_start"));
        assert!(text.contains("\"type\":\"message_start\""));
        assert!(text.contains("\"role\":\"assistant\""));
    }

    #[test]
    fn test_native_text_delta() {
        let mut fmt = StreamFormatter::native("claude-sonnet-4");
        // Start
        let start = b"data: {\"id\":\"c1\",\"model\":\"claude-sonnet-4\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Text delta
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\n";
        let output = fmt.convert(text_chunk);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: content_block_start"));
        assert!(text.contains("event: content_block_delta"));
        assert!(text.contains("\"type\":\"text_delta\""));
        assert!(text.contains("\"text\":\"Hello\""));
    }

    #[test]
    fn test_native_finish() {
        let mut fmt = StreamFormatter::native("claude-sonnet-4");
        // Start
        let start = b"data: {\"id\":\"c1\",\"model\":\"claude-sonnet-4\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Text
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n";
        fmt.convert(text_chunk);

        // Finish
        let finish = b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5}}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: content_block_stop"));
        assert!(text.contains("event: message_delta"));
        assert!(text.contains("\"stop_reason\":\"end_turn\""));
        assert!(text.contains("\"output_tokens\":5"));
    }

    #[test]
    fn test_native_done_marker() {
        let mut fmt = StreamFormatter::native("m");
        let start = b"data: {\"id\":\"c1\",\"model\":\"m\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        let done = b"data: [DONE]\n\n";
        let output = fmt.convert(done);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: message_stop"));
        assert!(text.contains("\"type\":\"message_stop\""));
    }

    #[test]
    fn test_multi_line_chunk() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        // Multiple data lines in one chunk
        let input = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\n";
        let output = fmt.convert(input);
        let text = std::str::from_utf8(&output).unwrap();

        // Should have both initial events and text delta
        assert!(text.contains("event: response.created"));
        assert!(text.contains("event: response.output_item.added"));
        assert!(text.contains("event: response.output_text.delta"));
        assert!(text.contains("\"text\":\"Hello\""));
    }

    // ── Responses SSE → OpenAI SSE tests ──

    #[test]
    fn test_responses_sse_to_openai_created() {
        let input =
            b"event: response.created\ndata: {\"id\":\"resp_1\",\"status\":\"in_progress\"}\n\n";
        let output = convert_responses_sse_to_openai(input, "gpt-4o");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.starts_with("data: "));
        assert!(text.contains("\"role\":\"assistant\""));
        assert!(text.contains("\"model\":\"gpt-4o\""));
    }

    #[test]
    fn test_responses_sse_to_openai_text_delta() {
        let input =
            b"event: response.output_text.delta\ndata: {\"type\":\"output_text\",\"text\":\"Hello\"}\n\n";
        let output = convert_responses_sse_to_openai(input, "gpt-4o");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"content\":\"Hello\""));
        assert!(text.contains("chat.completion.chunk"));
    }

    #[test]
    fn test_responses_sse_to_openai_completed() {
        let input = b"event: response.completed\ndata: {\"id\":\"resp_1\",\"status\":\"completed\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5}}\n\n";
        let output = convert_responses_sse_to_openai(input, "gpt-4o");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"finish_reason\":\"stop\""));
        assert!(text.contains("\"prompt_tokens\":10"));
        assert!(text.contains("\"completion_tokens\":5"));
        assert!(text.contains("data: [DONE]"));
    }

    #[test]
    fn test_responses_status_mapping() {
        // Test max_tokens → incomplete
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let start = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        let finish =
            b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"length\",\"delta\":{}}]}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();
        assert!(text.contains("\"status\":\"incomplete\""));
    }

    // ── Gemini SSE → OpenAI SSE tests ──

    #[test]
    fn test_gemini_sse_text_chunk() {
        let gemini_data = r#"data: {"candidates":[{"content":{"role":"model","parts":[{"text":"Hello world"}]}}]}"#;
        let input = format!("{}\n\n", gemini_data);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("data: "));
        assert!(text.contains("\"content\":\"Hello world\""));
        assert!(text.contains("chat.completion.chunk"));
        assert!(text.contains("\"model\":\"gemini-2.0-flash\""));
        assert!(text.contains("\"finish_reason\":null"));
    }

    #[test]
    fn test_gemini_sse_function_call_chunk() {
        let gemini_data = r#"data: {"candidates":[{"content":{"role":"model","parts":[{"functionCall":{"name":"get_weather","args":{"city":"London"}}}]}}]}"#;
        let input = format!("{}\n\n", gemini_data);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"tool_calls\""));
        assert!(text.contains("\"name\":\"get_weather\""));
        assert!(text.contains("\"arguments\""));
        assert!(text.contains("London"));
        assert!(text.contains("\"type\":\"function\""));
    }

    #[test]
    fn test_gemini_sse_finish_with_usage() {
        let gemini_data = r#"data: {"candidates":[{"content":{"role":"model","parts":[{"text":"done"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":10,"candidatesTokenCount":5,"totalTokenCount":15}}"#;
        let input = format!("{}\n\n", gemini_data);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        // Should have text content chunk + finish chunk + [DONE]
        assert!(text.contains("\"content\":\"done\""));
        assert!(text.contains("\"finish_reason\":\"stop\""));
        assert!(text.contains("\"prompt_tokens\":10"));
        assert!(text.contains("\"completion_tokens\":5"));
        assert!(text.contains("data: [DONE]"));
    }

    #[test]
    fn test_gemini_sse_usage_only_chunk() {
        // Gemini sometimes sends usage data in a separate final chunk
        // with no candidates. Verify we emit an OpenAI usage chunk.
        let input =
            "data: {\"usageMetadata\":{\"promptTokenCount\":10,\"candidatesTokenCount\":5}}\n\n";
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"prompt_tokens\":10"));
        assert!(text.contains("\"completion_tokens\":5"));
        assert!(text.contains("\"total_tokens\":15"));
        assert!(text.contains("\"choices\":[]"));
        // Should NOT have [DONE] — that comes from finish_reason
        assert!(!text.contains("[DONE]"));
    }

    #[test]
    fn test_gemini_sse_empty_chunk_ignored() {
        // A chunk with neither candidates nor usage should produce no output
        let input = "data: {}\n\n";
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();
        // Should pass through unchanged (no conversion possible)
        assert!(!text.contains("chat.completion.chunk"));
    }

    #[test]
    fn test_gemini_sse_thought_preserved() {
        let gemini_data = r#"data: {"candidates":[{"content":{"role":"model","parts":[{"text":"thinking...","thought":true},{"text":"visible"}]}}]}"#;
        let input = format!("{}\n\n", gemini_data);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        // Thought part preserved as reasoning_content, visible text as content
        assert!(text.contains("\"reasoning_content\":\"thinking...\""));
        assert!(text.contains("\"content\":\"visible\""));
    }

    #[test]
    fn test_gemini_sse_max_tokens_finish() {
        let gemini_data = r#"data: {"candidates":[{"content":{"role":"model","parts":[{"text":"cut"}]},"finishReason":"MAX_TOKENS"}]}"#;
        let input = format!("{}\n\n", gemini_data);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"finish_reason\":\"length\""));
    }

    #[test]
    fn test_gemini_sse_safety_finish() {
        let gemini_data = r#"data: {"candidates":[{"content":{"role":"model","parts":[]},"finishReason":"SAFETY"}]}"#;
        let input = format!("{}\n\n", gemini_data);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"finish_reason\":\"content_filter\""));
    }

    #[test]
    fn test_gemini_sse_multiple_chunks() {
        let chunk1 = "data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"text\":\"Hello\"}]}}]}\n\n";
        let chunk2 = "data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"text\":\" world\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":5,\"candidatesTokenCount\":2}}\n\n";
        let input = format!("{}{}", chunk1, chunk2);
        let output = convert_gemini_sse_to_openai(input.as_bytes(), "gemini-2.0-flash");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"content\":\"Hello\""));
        assert!(text.contains("\"content\":\" world\""));
        assert!(text.contains("\"finish_reason\":\"stop\""));
        assert!(text.contains("data: [DONE]"));
    }

    // ── Anthropic SSE → OpenAI SSE tests ──

    #[test]
    fn test_anthropic_sse_to_openai_text_delta() {
        let input = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}\n\n";
        let output = convert_anthropic_sse_to_openai(input.as_bytes(), "claude-sonnet-4-20250514");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.starts_with("data: "));
        assert!(text.contains("\"content\":\"Hello\""));
        assert!(text.contains("chat.completion.chunk"));
    }

    #[test]
    fn test_anthropic_sse_to_openai_message_start() {
        let input = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"claude-sonnet-4-20250514\",\"usage\":{\"input_tokens\":25,\"output_tokens\":0}}}\n\n";
        let output = convert_anthropic_sse_to_openai(input.as_bytes(), "claude-sonnet-4-20250514");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"role\":\"assistant\""));
        assert!(text.contains("\"prompt_tokens\":25"));
    }

    #[test]
    fn test_anthropic_sse_to_openai_finish_with_usage() {
        let input = "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":42}}\n\n";
        let output = convert_anthropic_sse_to_openai(input.as_bytes(), "claude-sonnet-4-20250514");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"finish_reason\":\"stop\""));
        assert!(text.contains("\"completion_tokens\":42"));
    }

    #[test]
    fn test_anthropic_sse_to_openai_message_stop() {
        let input = "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
        let output = convert_anthropic_sse_to_openai(input.as_bytes(), "claude-sonnet-4-20250514");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("data: [DONE]"));
    }

    #[test]
    fn test_anthropic_sse_to_openai_tool_use() {
        let input = "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_01\",\"name\":\"get_weather\",\"input\":{}}}\n\n";
        let output = convert_anthropic_sse_to_openai(input.as_bytes(), "claude-sonnet-4-20250514");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"tool_calls\""));
        assert!(text.contains("\"id\":\"toolu_01\""));
        assert!(text.contains("\"name\":\"get_weather\""));
    }

    #[test]
    fn test_anthropic_sse_to_openai_tool_use_finish() {
        let input = "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":10}}\n\n";
        let output = convert_anthropic_sse_to_openai(input.as_bytes(), "claude-sonnet-4-20250514");
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"finish_reason\":\"tool_calls\""));
    }

    // ── StreamFormatter::Anthropic output tests ──

    #[test]
    fn test_anthropic_formatter_initial_event() {
        let mut fmt = StreamFormatter::anthropic("claude-sonnet-4-20250514");
        let input = b"data: {\"id\":\"chatcmpl-1\",\"model\":\"claude-sonnet-4-20250514\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        let output = fmt.convert(input);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: message_start"));
        assert!(text.contains("\"type\":\"message_start\""));
        assert!(text.contains("\"role\":\"assistant\""));
        assert!(text.contains("\"model\":\"claude-sonnet-4-20250514\""));
    }

    #[test]
    fn test_anthropic_formatter_text_delta() {
        let mut fmt = StreamFormatter::anthropic("claude-sonnet-4-20250514");
        // Start
        let start = b"data: {\"id\":\"c1\",\"model\":\"claude-sonnet-4-20250514\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Text delta
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\n";
        let output = fmt.convert(text_chunk);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: content_block_start"));
        assert!(text.contains("event: content_block_delta"));
        assert!(text.contains("\"type\":\"text_delta\""));
        assert!(text.contains("\"text\":\"Hello\""));
    }

    #[test]
    fn test_anthropic_formatter_finish() {
        let mut fmt = StreamFormatter::anthropic("claude-sonnet-4-20250514");
        // Start
        let start = b"data: {\"id\":\"c1\",\"model\":\"claude-sonnet-4-20250514\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Text
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n";
        fmt.convert(text_chunk);

        // Finish with usage
        let finish = b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5}}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: content_block_stop"));
        assert!(text.contains("event: message_delta"));
        assert!(text.contains("\"stop_reason\":\"end_turn\""));
        assert!(text.contains("\"output_tokens\":5"));
        assert!(text.contains("event: message_stop"));
    }

    #[test]
    fn test_anthropic_formatter_done_marker() {
        let mut fmt = StreamFormatter::anthropic("m");
        let start = b"data: {\"id\":\"c1\",\"model\":\"m\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Text to open a block
        let text_chunk = b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\n\n";
        fmt.convert(text_chunk);

        let done = b"data: [DONE]\n\n";
        let output = fmt.convert(done);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: content_block_stop"));
        assert!(text.contains("event: message_delta"));
        assert!(text.contains("\"stop_reason\":\"end_turn\""));
        assert!(text.contains("event: message_stop"));
    }

    // ── Responses streaming: reasoning_content tests ──

    #[test]
    fn test_responses_formatter_reasoning_content() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let start = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Reasoning delta
        let reasoning = b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"reasoning_content\":\"Let me think...\"}}]}\n\n";
        let output = fmt.convert(reasoning);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: response.reasoning.delta"));
        assert!(text.contains("\"text\":\"Let me think...\""));
    }

    #[test]
    fn test_responses_formatter_reasoning_then_text() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let start = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Reasoning delta
        let reasoning = b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"reasoning_content\":\"thinking\"}}]}\n\n";
        fmt.convert(reasoning);

        // Text delta (should flush reasoning)
        let text_chunk =
            b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\n";
        let output = fmt.convert(text_chunk);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: response.reasoning.done"));
        assert!(text.contains("event: response.output_text.delta"));
        assert!(text.contains("\"text\":\"Hello\""));
    }

    #[test]
    fn test_responses_formatter_reasoning_flushed_on_finish() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let start = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        // Only reasoning, no text
        let reasoning = b"data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"reasoning_content\":\"deep thought\"}}]}\n\n";
        fmt.convert(reasoning);

        // Finish
        let finish =
            b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}]}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("event: response.reasoning.done"));
        assert!(text.contains("event: response.completed"));
    }

    #[test]
    fn test_responses_formatter_error_finish_reason() {
        let mut fmt = StreamFormatter::responses("gpt-4o");
        let start = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        let finish =
            b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"error\",\"delta\":{}}]}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"status\":\"failed\""));
    }

    #[test]
    fn test_native_formatter_error_finish_reason() {
        let mut fmt = StreamFormatter::native("gpt-4o");
        let start = b"data: {\"id\":\"c1\",\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        let finish =
            b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"error\",\"delta\":{}}]}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"stop_reason\":\"error\""));
        assert!(text.contains("event: message_stop"));
    }

    #[test]
    fn test_anthropic_formatter_error_finish_reason() {
        let mut fmt = StreamFormatter::anthropic("claude-sonnet-4-20250514");
        let start = b"data: {\"id\":\"c1\",\"model\":\"claude-sonnet-4-20250514\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n";
        fmt.convert(start);

        let finish =
            b"data: {\"id\":\"c1\",\"choices\":[{\"finish_reason\":\"error\",\"delta\":{}}]}\n\n";
        let output = fmt.convert(finish);
        let text = std::str::from_utf8(&output).unwrap();

        assert!(text.contains("\"stop_reason\":\"error\""));
        assert!(text.contains("event: message_stop"));
    }

    // ── SseLineBuffer tests ──

    #[test]
    fn test_sse_line_buffer_complete_line() {
        let mut buf = SseLineBuffer::new();
        let result = buf.feed(b"data: hello\n");
        assert_eq!(result, Some(b"data: hello\n".to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_incomplete_line_buffered() {
        let mut buf = SseLineBuffer::new();
        let result = buf.feed(b"data: hel");
        assert_eq!(result, None);
    }

    #[test]
    fn test_sse_line_buffer_split_across_chunks() {
        let mut buf = SseLineBuffer::new();

        // First chunk: partial SSE event
        let r1 = buf.feed(b"data: {\"id\":\"123");
        assert_eq!(r1, None);

        // Second chunk: completes the line
        let r2 = buf.feed(b"\"}\n\n");
        let expected = b"data: {\"id\":\"123\"}\n\n";
        assert_eq!(r2, Some(expected.to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_multiple_complete_lines() {
        let mut buf = SseLineBuffer::new();
        let input = b"event: message\ndata: hello\n\n";
        let result = buf.feed(input);
        assert_eq!(result, Some(input.to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_trailing_partial_preserved() {
        let mut buf = SseLineBuffer::new();

        // Feed chunk with one complete line and one partial
        let result = buf.feed(b"data: first\ndata: sec");
        assert_eq!(result, Some(b"data: first\n".to_vec()));

        // Complete the partial line
        let result = buf.feed(b"ond\n");
        assert_eq!(result, Some(b"data: second\n".to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_empty_input() {
        let mut buf = SseLineBuffer::new();
        let result = buf.feed(b"");
        assert_eq!(result, None);
    }

    #[test]
    fn test_sse_line_buffer_only_newlines() {
        let mut buf = SseLineBuffer::new();
        let result = buf.feed(b"\n\n");
        assert_eq!(result, Some(b"\n\n".to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_invalid_utf8_passthrough() {
        let mut buf = SseLineBuffer::new();
        let invalid = &[0xFF, 0xFE, 0xFD];
        let result = buf.feed(invalid);
        assert_eq!(result, Some(invalid.to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_safety_valve_flushes_at_4mb() {
        let mut buf = SseLineBuffer::new();

        // Feed 5 MB of data without any newlines
        let chunk = vec![b'x'; 5 * 1024 * 1024];
        let result = buf.feed(&chunk);

        // Safety valve should flush the entire buffer
        assert!(result.is_some());
        assert_eq!(result.unwrap().len(), 5 * 1024 * 1024);
    }

    #[test]
    fn test_sse_line_buffer_realistic_sse_stream() {
        let mut buf = SseLineBuffer::new();

        // Chunk 1: complete event + start of next (partial)
        let r1 = buf.feed(b"event: response.created\ndata: {\"id\":\"resp_1\"}\n\nevent: response.output_text.del");
        let out1 = r1.unwrap();
        // rfind('\n') returns the last \n in the second blank line,
        // so "event: response.output_text.del" is buffered as remainder
        assert_eq!(
            std::str::from_utf8(&out1).unwrap(),
            "event: response.created\ndata: {\"id\":\"resp_1\"}\n\n"
        );

        // Chunk 2: completes the partial line
        let r2 = buf.feed(b"ta\ndata: {\"text\":\"Hi\"}\n\n");
        let out2 = r2.unwrap();
        assert_eq!(
            std::str::from_utf8(&out2).unwrap(),
            "event: response.output_text.delta\ndata: {\"text\":\"Hi\"}\n\n"
        );
    }

    #[test]
    fn test_sse_line_buffer_realistic_tcp_splitting() {
        let mut buf = SseLineBuffer::new();

        // TCP chunk 1: ends mid-event
        let r1 = buf.feed(b"data: {\"text\":\"hel");
        assert_eq!(r1, None, "partial line should be buffered");

        // TCP chunk 2: completes first event, starts second
        let r2 = buf.feed(b"lo\"}\n\ndata: {\"text\":\"wor");
        let out2 = r2.unwrap();
        assert_eq!(
            std::str::from_utf8(&out2).unwrap(),
            "data: {\"text\":\"hello\"}\n\n"
        );

        // TCP chunk 3: completes second event
        let r3 = buf.feed(b"ld\"}\n\n");
        let out3 = r3.unwrap();
        assert_eq!(
            std::str::from_utf8(&out3).unwrap(),
            "data: {\"text\":\"world\"}\n\n"
        );
    }

    #[test]
    fn test_sse_line_buffer_consecutive_feeds_accumulate() {
        let mut buf = SseLineBuffer::new();

        // Three partial feeds before a complete line
        assert_eq!(buf.feed(b"da"), None);
        assert_eq!(buf.feed(b"ta: "), None);
        assert_eq!(buf.feed(b"ok"), None);

        let result = buf.feed(b"\n");
        assert_eq!(result, Some(b"data: ok\n".to_vec()));
    }

    #[test]
    fn test_sse_line_buffer_buffer_cleared_after_complete() {
        let mut buf = SseLineBuffer::new();

        // Complete line should clear buffer
        buf.feed(b"line1\n");

        // Next feed starts fresh
        let r = buf.feed(b"line2\n");
        assert_eq!(r, Some(b"line2\n".to_vec()));
    }
}
