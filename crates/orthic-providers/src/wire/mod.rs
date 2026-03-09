//! Wire format conversion layer.
//!
//! Converts between internal UniversalRequest/UniversalResponse and external
//! wire formats: OpenAI Chat Completions, OpenAI Responses API, Anthropic
//! Messages, and Google Gemini.
//! This is the translation boundary between HTTP and internal types.
//!
//! # Design note: `unwrap_or_default()` usage
//!
//! This module deliberately uses `unwrap_or_default()` when extracting fields
//! from provider JSON responses (e.g. `.as_str().unwrap_or_default()`). Provider
//! APIs may omit optional fields or return unexpected types; treating missing
//! values as empty strings / zero rather than panicking keeps the gateway
//! resilient against provider-side schema drift. All call sites have been
//! audited and confirmed safe — the fallback values produce valid (if
//! incomplete) internal representations that flow through the rest of the
//! pipeline without issue.

pub mod stream;

use crate::types::*;
use orthic_telemetry::debug_;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Conversion report
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// API version constant for the Orthic Native format.
pub const ORTHIC_API_VERSION: &str = "2026-03-01";

/// Tracks content blocks dropped during format conversion.
#[derive(Debug, Clone, Default)]
pub struct ConversionReport {
    /// (block_type, reason) for each dropped block.
    pub dropped: Vec<(&'static str, &'static str)>,
}

impl ConversionReport {
    /// True if no blocks were dropped.
    pub fn is_clean(&self) -> bool {
        self.dropped.is_empty()
    }

    /// Format as header value, e.g. "image(2),audio(1)".
    pub fn header_value(&self) -> String {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for (block_type, _) in &self.dropped {
            *counts.entry(block_type).or_default() += 1;
        }
        let mut parts: Vec<String> = counts
            .into_iter()
            .map(|(k, v)| format!("{k}({v})"))
            .collect();
        parts.sort();
        parts.join(",")
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Request parsing: OpenAI JSON → UniversalRequest
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Parse an OpenAI Chat Completions format request body into UniversalRequest.
///
/// Handles the string `content` field in messages, `stream_options`, etc.
/// The custom deserializer on UniversalMessage handles string→ContentBlock
/// conversion automatically.
pub fn parse_openai_request(body: &[u8]) -> Result<UniversalRequest, serde_json::Error> {
    serde_json::from_slice(body)
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Response serialization: UniversalResponse → OpenAI JSON
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// OpenAI Chat Completions response wire format.
#[derive(Serialize)]
struct OpenAIResponse {
    id: String,
    object: String,
    created: u64,
    model: String,
    choices: Vec<OpenAIChoice>,
    usage: Option<OpenAIUsage>,
}

#[derive(Serialize)]
struct OpenAIChoice {
    index: u32,
    message: OpenAIMessage,
    finish_reason: Option<String>,
}

#[derive(Serialize)]
struct OpenAIMessage {
    role: String,
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<OpenAIToolCall>>,
    /// Reasoning/thinking content (DeepSeek/Anthropic convention for OpenAI-compat clients).
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_content: Option<String>,
}

#[derive(Serialize)]
struct OpenAIToolCall {
    id: String,
    #[serde(rename = "type")]
    call_type: String,
    function: OpenAIFunction,
}

#[derive(Serialize)]
struct OpenAIFunction {
    name: String,
    arguments: String,
}

#[derive(Serialize)]
struct OpenAIUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    cached_input_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_creation_input_tokens: Option<u32>,
}

/// Convert a UniversalResponse to OpenAI Chat Completions JSON format.
///
/// Returns the JSON value and a report of any dropped content blocks.
pub fn to_openai_response(
    resp: &UniversalResponse,
    policy: ConversionPolicy,
) -> Result<(Value, ConversionReport), crate::ProviderError> {
    let mut report = ConversionReport::default();
    let (text_content, tool_calls, reasoning_content) =
        extract_openai_content(&resp.content, policy, &mut report)?;

    let finish_reason = resp.stop_reason.map(|s| match s {
        StopReason::Stop => "stop",
        StopReason::MaxTokens => "length",
        StopReason::ToolUse => "tool_calls",
        StopReason::ContentFilter => "content_filter",
        StopReason::Error => "error",
    });

    let message = OpenAIMessage {
        role: "assistant".into(),
        content: if text_content.is_empty() {
            None
        } else {
            Some(text_content)
        },
        tool_calls: if tool_calls.is_empty() {
            None
        } else {
            Some(tool_calls)
        },
        reasoning_content,
    };

    let created = resp.created_at.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    });

    let openai_resp = OpenAIResponse {
        id: resp.id.clone(),
        object: "chat.completion".into(),
        created,
        model: resp.model.clone(),
        choices: vec![OpenAIChoice {
            index: 0,
            message,
            finish_reason: finish_reason.map(String::from),
        }],
        usage: Some(OpenAIUsage {
            prompt_tokens: resp.usage.input_tokens,
            completion_tokens: resp.usage.output_tokens,
            total_tokens: resp.usage.total_tokens(),
            cached_input_tokens: resp.usage.cache_read_tokens,
            cache_creation_input_tokens: resp.usage.cache_creation_tokens,
        }),
    };

    let json_val = serde_json::to_value(openai_resp).map_err(|e| {
        crate::ProviderError::Request(format!("response serialization failed: {e}"))
    })?;
    Ok((json_val, report))
}

/// Extract text, tool calls, and reasoning content from ContentBlocks for OpenAI format.
fn extract_openai_content(
    blocks: &[ContentBlock],
    policy: ConversionPolicy,
    report: &mut ConversionReport,
) -> Result<(String, Vec<OpenAIToolCall>, Option<String>), crate::ProviderError> {
    let mut text_parts = Vec::new();
    let mut tool_calls = Vec::new();
    let mut thinking_parts = Vec::new();

    for block in blocks {
        match block {
            ContentBlock::Text { text, .. } => {
                text_parts.push(text.as_str());
            }
            ContentBlock::ToolUse { id, name, input } => {
                tool_calls.push(OpenAIToolCall {
                    id: id.clone(),
                    call_type: "function".into(),
                    function: OpenAIFunction {
                        name: name.clone(),
                        arguments: input.to_string(),
                    },
                });
            }
            ContentBlock::Thinking {
                thinking, redacted, ..
            } if !redacted => {
                thinking_parts.push(thinking.as_str());
            }
            // Redacted thinking blocks are intentionally omitted (provider-side
            // redaction). Not a format limitation — do not report as dropped.
            ContentBlock::Thinking { redacted: true, .. } => {}
            other => {
                record_drop(
                    other.type_name(),
                    "not representable in OpenAI format",
                    policy,
                    report,
                )?;
            }
        }
    }

    let reasoning = if thinking_parts.is_empty() {
        None
    } else {
        Some(thinking_parts.join(""))
    };

    Ok((text_parts.join(""), tool_calls, reasoning))
}

/// Record a dropped content block, respecting the conversion policy.
fn record_drop(
    block_type: &'static str,
    reason: &'static str,
    policy: ConversionPolicy,
    report: &mut ConversionReport,
) -> Result<(), crate::ProviderError> {
    match policy {
        ConversionPolicy::Strict => Err(crate::ProviderError::Conversion(format!(
            "content block '{block_type}' cannot be converted: {reason}"
        ))),
        ConversionPolicy::Graceful => {
            report.dropped.push((block_type, reason));
            Ok(())
        }
        ConversionPolicy::Silent => Ok(()),
    }
}

/// Parse an OpenAI Chat Completions response body into UniversalResponse.
///
/// Used when reading cached responses or parsing compatible provider responses.
pub fn parse_openai_response(body: &[u8]) -> Result<UniversalResponse, serde_json::Error> {
    let raw: OpenAIResponseRaw = serde_json::from_slice(body)?;
    Ok(raw.into_unified())
}

/// Parse an OpenAI Chat Completions response from string.
pub fn parse_openai_response_str(body: &str) -> Result<UniversalResponse, serde_json::Error> {
    let raw: OpenAIResponseRaw = serde_json::from_str(body)?;
    Ok(raw.into_unified())
}

// ── Raw types for parsing OpenAI response ──

#[derive(Deserialize)]
struct OpenAIResponseRaw {
    id: String,
    #[allow(dead_code)]
    object: Option<String>,
    created: Option<u64>,
    model: String,
    choices: Vec<OpenAIChoiceRaw>,
    usage: Option<OpenAIUsageRaw>,
    /// OpenAI model fingerprint for reproducibility.
    #[serde(default)]
    system_fingerprint: Option<String>,
}

#[derive(Deserialize)]
struct OpenAIChoiceRaw {
    #[allow(dead_code)]
    index: Option<u32>,
    message: OpenAIMessageRaw,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct OpenAIMessageRaw {
    #[allow(dead_code)]
    role: Option<String>,
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<OpenAIToolCallRaw>>,
    /// Reasoning/thinking content (DeepSeek/Anthropic convention).
    #[serde(default)]
    reasoning_content: Option<String>,
}

#[derive(Deserialize)]
struct OpenAIToolCallRaw {
    id: String,
    #[allow(dead_code)]
    #[serde(rename = "type")]
    call_type: Option<String>,
    function: OpenAIFunctionRaw,
}

#[derive(Deserialize)]
struct OpenAIFunctionRaw {
    name: String,
    arguments: String,
}

#[derive(Deserialize)]
struct OpenAIUsageRaw {
    prompt_tokens: u32,
    completion_tokens: u32,
    #[allow(dead_code)]
    total_tokens: Option<u32>,
    #[serde(default)]
    cached_input_tokens: Option<u32>,
    #[serde(default)]
    cache_creation_input_tokens: Option<u32>,
    /// OpenAI o1/o3 reasoning token breakdown.
    #[serde(default)]
    completion_tokens_details: Option<OpenAICompletionTokensDetails>,
}

/// Nested token details from OpenAI o-series models.
#[derive(Deserialize, Default)]
struct OpenAICompletionTokensDetails {
    #[serde(default)]
    reasoning_tokens: Option<u32>,
}

impl OpenAIResponseRaw {
    fn into_unified(self) -> UniversalResponse {
        let choice = self.choices.into_iter().next();
        let (content, stop_reason) = match choice {
            Some(c) => {
                let mut blocks = Vec::new();

                // Reasoning/thinking content (placed before text, matching Anthropic convention)
                if let Some(reasoning) = c.message.reasoning_content {
                    if !reasoning.is_empty() {
                        blocks.push(ContentBlock::Thinking {
                            thinking: reasoning,
                            signature: None,
                            summary: None,
                            redacted: false,
                        });
                    }
                }

                // Text content
                if let Some(text) = c.message.content {
                    if !text.is_empty() {
                        blocks.push(ContentBlock::Text {
                            text,
                            cache_control: None,
                            annotations: None,
                        });
                    }
                }

                // Tool calls
                if let Some(tool_calls) = c.message.tool_calls {
                    for tc in tool_calls {
                        let input = serde_json::from_str(&tc.function.arguments)
                            .unwrap_or(Value::String(tc.function.arguments.clone()));
                        blocks.push(ContentBlock::ToolUse {
                            id: tc.id,
                            name: tc.function.name,
                            input,
                        });
                    }
                }

                let stop = c.finish_reason.as_deref().map(|r| match r {
                    "stop" => StopReason::Stop,
                    "length" => StopReason::MaxTokens,
                    "tool_calls" => StopReason::ToolUse,
                    "content_filter" => StopReason::ContentFilter,
                    "error" => StopReason::Error,
                    _ => StopReason::Stop,
                });

                (blocks, stop)
            }
            None => (vec![], None),
        };

        let usage = self.usage.map(|u| Usage {
            input_tokens: u.prompt_tokens,
            output_tokens: u.completion_tokens,
            thinking_tokens: u.completion_tokens_details.and_then(|d| d.reasoning_tokens),
            cache_creation_tokens: u.cache_creation_input_tokens,
            cache_read_tokens: u.cached_input_tokens,
            search_queries: None,
        });

        // Extract provider-specific metadata (system_fingerprint, created).
        let provider_metadata = {
            let mut data = serde_json::Map::new();
            if let Some(fp) = self.system_fingerprint {
                data.insert("system_fingerprint".into(), Value::String(fp));
            }
            if let Some(ts) = self.created {
                data.insert("created".into(), Value::Number(ts.into()));
            }
            if data.is_empty() {
                None
            } else {
                Some(serde_json::json!({
                    "provider": "openai",
                    "data": Value::Object(data),
                }))
            }
        };

        UniversalResponse {
            id: self.id,
            model: self.model,
            content,
            stop_reason,
            usage: usage.unwrap_or_default(),
            created_at: self.created,
            status: Some(ResponseStatus::Completed),
            provider_metadata,
            ..Default::default()
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Request serialization: UniversalRequest → OpenAI JSON body
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Serialize a UniversalRequest to OpenAI Chat Completions JSON body.
///
/// Handles cross-format conversion:
/// - Converts top-level `system` blocks to a system message in messages[]
/// - Merges `provider_params` into the body
/// - Strips non-OpenAI fields (session_id, thinking, etc.)
pub fn to_openai_request_body(req: &UniversalRequest) -> Result<Vec<u8>, serde_json::Error> {
    // Fast path when no cross-format fields are set, no Orthic-only fields present,
    // and no tool content blocks that need conversion to OpenAI sibling format.
    if req.system.is_none()
        && req.provider_params.is_none()
        && req.session_id.is_none()
        && req.previous_response_id.is_none()
        && req.store.is_none()
        && req.thinking.is_none()
        && req.response_format.is_none()
        && !has_tool_content_blocks(req)
    {
        return serde_json::to_vec(req);
    }

    let mut body = serde_json::to_value(req)?;

    // Convert top-level system → system message in messages[].
    // OpenAI Chat Completions expects {role: "system"} in the messages array,
    // not a separate `system` field (which comes from Anthropic/Responses inbound).
    if let Some(system) = body.as_object_mut().and_then(|o| o.remove("system")) {
        if let Some(messages) = body.get_mut("messages").and_then(|m| m.as_array_mut()) {
            let sys_text = extract_system_text(&system);
            if !sys_text.is_empty() {
                let sys_msg = serde_json::json!({"role": "system", "content": sys_text});
                messages.insert(0, sys_msg);
            }
        }
    }

    // Merge provider_params into body (user-specified provider-specific fields).
    if let Some(params) = body
        .as_object_mut()
        .and_then(|o| o.remove("provider_params"))
    {
        if let (Some(obj), Some(body_obj)) = (params.as_object(), body.as_object_mut()) {
            for (k, v) in obj {
                body_obj.entry(k).or_insert_with(|| v.clone());
            }
        }
    }

    // Convert response_format from tagged enum to OpenAI format.
    if let Some(obj) = body.as_object_mut() {
        if let Some(rf) = obj.remove("response_format") {
            if let Some(rf_type) = rf.get("type").and_then(|t| t.as_str()) {
                let openai_rf = match rf_type {
                    "json_object" => serde_json::json!({"type": "json_object"}),
                    "json_schema" => {
                        let mut schema_obj = serde_json::json!({"type": "json_schema"});
                        if let Some(name) = rf.get("name") {
                            schema_obj["json_schema"] = serde_json::json!({
                                "name": name,
                                "schema": rf.get("schema").cloned().unwrap_or(Value::Object(Default::default())),
                                "strict": rf.get("strict").and_then(|s| s.as_bool()).unwrap_or(false),
                            });
                        }
                        schema_obj
                    }
                    _ => serde_json::json!({"type": "text"}),
                };
                obj.insert("response_format".into(), openai_rf);
            }
        }
    }

    // Strip non-OpenAI fields that may leak via serde.
    if let Some(obj) = body.as_object_mut() {
        obj.remove("session_id");
        obj.remove("previous_response_id");
        obj.remove("store");
        obj.remove("thinking");
        obj.remove("conversion_policy");
    }

    // Convert internal ToolUse/ToolResult blocks back to OpenAI format.
    // Internal: assistant message has ToolUse in content[], user message has ToolResult in content[].
    // OpenAI: assistant message has tool_calls[], tool messages have role:"tool".
    if let Some(messages) = body.get_mut("messages").and_then(|m| m.as_array_mut()) {
        convert_messages_to_openai_format(messages);
    }

    serde_json::to_vec(&body)
}

/// Convert internal content-block-based messages to OpenAI wire format.
///
/// - ToolUse blocks on assistant messages → `tool_calls` array
/// - ToolResult blocks on user messages → separate `role: "tool"` messages
///
/// **Request-path note:** Thinking blocks in conversation history are dropped here
/// because OpenAI does not support thinking/reasoning in message content arrays.
/// This is format adaptation, not data loss — the thinking was already consumed by
/// the originating model. ConversionPolicy is not applied on the request path
/// (it only governs response-path conversions).
fn convert_messages_to_openai_format(messages: &mut Vec<Value>) {
    let mut i = 0;
    while i < messages.len() {
        let msg = &messages[i];
        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");

        if role == "assistant" {
            // Check content for ToolUse blocks → move to tool_calls
            if let Some(content) = msg.get("content").and_then(|c| c.as_array()) {
                let mut tool_calls = Vec::new();
                let mut text_parts = Vec::new();

                for block in content {
                    let btype = block.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    match btype {
                        "tool_use" => {
                            let id = block.get("id").and_then(|v| v.as_str()).unwrap_or("");
                            let name = block.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let input = block
                                .get("input")
                                .cloned()
                                .unwrap_or(Value::Object(Default::default()));
                            tool_calls.push(serde_json::json!({
                                "id": id,
                                "type": "function",
                                "function": {
                                    "name": name,
                                    "arguments": input.to_string(),
                                },
                            }));
                        }
                        "text" => {
                            if let Some(t) = block.get("text").and_then(|v| v.as_str()) {
                                if !t.is_empty() {
                                    text_parts.push(t.to_string());
                                }
                            }
                        }
                        _ => {}
                    }
                }

                if !tool_calls.is_empty() {
                    let text = text_parts.join("");
                    let mut new_msg = serde_json::json!({"role": "assistant"});
                    if !text.is_empty() {
                        new_msg["content"] = Value::String(text);
                    } else {
                        new_msg["content"] = Value::Null;
                    }
                    new_msg["tool_calls"] = Value::Array(tool_calls);
                    messages[i] = new_msg;
                }
            }
            i += 1;
        } else if role == "user" {
            // Check content for ToolResult blocks → split into role:"tool" messages
            if let Some(content) = msg.get("content").and_then(|c| c.as_array()) {
                let mut tool_results = Vec::new();
                let mut other_blocks = Vec::new();

                for block in content {
                    let btype = block.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    if btype == "tool_result" {
                        tool_results.push(block.clone());
                    } else {
                        other_blocks.push(block.clone());
                    }
                }

                if !tool_results.is_empty() {
                    // Replace current message with non-tool-result content (if any)
                    let mut replacement = Vec::new();
                    if !other_blocks.is_empty() {
                        let mut user_msg = messages[i].clone();
                        user_msg["content"] = Value::Array(other_blocks);
                        replacement.push(user_msg);
                    }

                    // Create separate tool messages
                    for tr in &tool_results {
                        let tool_use_id =
                            tr.get("tool_use_id").and_then(|v| v.as_str()).unwrap_or("");
                        let text = tr
                            .get("content")
                            .and_then(|c| c.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                                    .collect::<Vec<_>>()
                                    .join("")
                            })
                            .unwrap_or_default();
                        let is_error = tr
                            .get("is_error")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let mut tool_msg = serde_json::json!({
                            "role": "tool",
                            "tool_call_id": tool_use_id,
                            "content": text,
                        });
                        if is_error {
                            tool_msg["is_error"] = Value::Bool(true);
                        }
                        replacement.push(tool_msg);
                    }

                    // Splice replacement messages into the array
                    messages.splice(i..=i, replacement.into_iter());
                    // Don't increment i, re-examine at current position
                    continue;
                }
            }
            i += 1;
        } else {
            i += 1;
        }
    }
}

/// Check if any message contains ToolUse or ToolResult content blocks
/// that need conversion to OpenAI sibling format (tool_calls[] / role:"tool").
fn has_tool_content_blocks(req: &UniversalRequest) -> bool {
    req.messages.iter().any(|msg| {
        msg.content.iter().any(|b| {
            matches!(
                b,
                ContentBlock::ToolUse { .. } | ContentBlock::ToolResult { .. }
            )
        })
    })
}

/// Extract concatenated text from a serialized Vec<ContentBlock>.
fn extract_system_text(system_value: &Value) -> String {
    match system_value.as_array() {
        Some(blocks) => blocks
            .iter()
            .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        None => String::new(),
    }
}

/// Merge provider_params into an outbound request body.
///
/// Keys from provider_params are added only if not already present
/// in the body (request-level fields take precedence).
fn merge_provider_params(body: &mut Value, params: &Option<Value>) {
    let Some(ref params) = params else { return };
    let Some(obj) = params.as_object() else {
        return;
    };
    let Some(body_obj) = body.as_object_mut() else {
        return;
    };
    for (k, v) in obj {
        body_obj.entry(k).or_insert_with(|| v.clone());
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Responses API: request parsing + response serialization
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Responses API request wire format.
#[derive(Deserialize)]
struct ResponsesRequest {
    model: String,
    input: ResponsesInput,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    tools: Option<Vec<Value>>,
    #[serde(default)]
    previous_response_id: Option<String>,
    #[serde(default)]
    store: Option<bool>,
    #[serde(default)]
    max_output_tokens: Option<u32>,
    #[serde(default)]
    temperature: Option<f32>,
    #[serde(default)]
    top_p: Option<f32>,
    #[serde(default)]
    stream: Option<bool>,
    #[serde(default)]
    reasoning: Option<Value>,
}

/// Responses API input: either a string or array of Items.
#[derive(Deserialize)]
#[serde(untagged)]
enum ResponsesInput {
    Text(String),
    Items(Vec<ResponsesInputItem>),
}

/// A single input Item in Responses API format.
#[derive(Deserialize)]
struct ResponsesInputItem {
    #[serde(rename = "type")]
    item_type: String,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    content: Option<Value>,
    // function_call_output fields
    #[serde(default)]
    call_id: Option<String>,
    #[serde(default)]
    output: Option<String>,
    // function_call fields
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
    #[serde(default)]
    id: Option<String>,
    // reasoning fields
    #[serde(default)]
    summary: Option<Vec<Value>>,
    // web_search_call fields
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    results: Option<Vec<Value>>,
    // file_search_call fields
    #[serde(default)]
    queries: Option<Vec<String>>,
    // mcp_call fields
    #[serde(default)]
    server_label: Option<String>,
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    result: Option<Value>,
    // code execution fields
    #[serde(default)]
    code: Option<String>,
}

/// Parse Responses API format request → UniversalRequest.
pub fn parse_responses_request(body: &[u8]) -> Result<UniversalRequest, serde_json::Error> {
    let raw: ResponsesRequest = serde_json::from_slice(body)?;

    // Convert input → messages
    let messages = match raw.input {
        ResponsesInput::Text(text) => vec![UniversalMessage::text(Role::User, text)],
        ResponsesInput::Items(items) => convert_responses_items(items),
    };

    // Convert instructions → system
    let system = raw.instructions.map(|text| {
        vec![ContentBlock::Text {
            text,
            cache_control: None,
            annotations: None,
        }]
    });

    // Convert tools
    let tools = raw.tools.map(|tool_values| {
        tool_values
            .into_iter()
            .filter_map(convert_responses_tool)
            .collect()
    });

    // Convert reasoning → thinking config
    let thinking = raw.reasoning.and_then(|v| {
        let summary = v.get("effort").and_then(|e| e.as_str());
        // Map effort levels to budget tokens
        let budget = match summary {
            Some("high") => Some(16000),
            Some("medium") => Some(8000),
            Some("low") => Some(4000),
            _ => None,
        };
        budget.map(|b| ThinkingConfig {
            enabled: true,
            budget_tokens: Some(b),
        })
    });

    Ok(UniversalRequest {
        model: raw.model,
        messages,
        system,
        previous_response_id: raw.previous_response_id,
        store: raw.store,
        tools,
        max_tokens: raw.max_output_tokens,
        temperature: raw.temperature,
        top_p: raw.top_p,
        stream: raw.stream.unwrap_or(false),
        thinking,
        ..Default::default()
    })
}

/// Convert Responses API input Items → UniversalMessages.
fn convert_responses_items(items: Vec<ResponsesInputItem>) -> Vec<UniversalMessage> {
    let mut messages = Vec::new();

    for item in items {
        match item.item_type.as_str() {
            "message" => {
                let role = match item.role.as_deref() {
                    Some("user") => Role::User,
                    Some("assistant") => Role::Assistant,
                    Some("system") => Role::System,
                    _ => Role::User,
                };
                let blocks = parse_responses_content(item.content);
                messages.push(UniversalMessage::with_blocks(role, blocks));
            }
            "function_call" => {
                // Model's tool call → assistant message with ToolUse block
                let id = item.id.or(item.call_id).unwrap_or_default();
                let name = item.name.unwrap_or_default();
                let input: Value = item
                    .arguments
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or(Value::Object(Default::default()));
                messages.push(UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::ToolUse { id, name, input }],
                ));
            }
            "function_call_output" => {
                // Tool result → user message with ToolResult block
                let tool_use_id = item.call_id.unwrap_or_default();
                let output_text = item.output.unwrap_or_default();
                messages.push(UniversalMessage::with_blocks(
                    Role::User,
                    vec![ContentBlock::ToolResult {
                        tool_use_id,
                        content: vec![ToolResultContent::Text { text: output_text }],
                        is_error: None,
                    }],
                ));
            }
            "reasoning" => {
                // Reasoning → assistant message with Thinking block
                let summary_text = item
                    .summary
                    .as_ref()
                    .and_then(|parts| parts.first())
                    .and_then(|p| p.get("text").and_then(|t| t.as_str()))
                    .map(|s| s.to_string());
                messages.push(UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::Thinking {
                        thinking: summary_text.clone().unwrap_or_default(),
                        signature: None,
                        summary: summary_text,
                        redacted: false,
                    }],
                ));
            }
            "web_search_call" => {
                let id = item.id.unwrap_or_default();
                let status = parse_builtin_status(item.status.as_deref());
                let results = item.results.map(|arr| {
                    arr.into_iter()
                        .filter_map(|v| serde_json::from_value(v).ok())
                        .collect()
                });
                messages.push(UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::WebSearchCall {
                        id,
                        query: item.query,
                        results,
                        status,
                    }],
                ));
            }
            "file_search_call" => {
                let id = item.id.unwrap_or_default();
                let status = parse_builtin_status(item.status.as_deref());
                let results = item.results.map(|arr| {
                    arr.into_iter()
                        .filter_map(|v| serde_json::from_value(v).ok())
                        .collect()
                });
                messages.push(UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::FileSearchCall {
                        id,
                        queries: item.queries,
                        results,
                        status,
                    }],
                ));
            }
            "mcp_call" | "mcp_call_in_progress" => {
                let id = item.id.unwrap_or_default();
                let status = parse_builtin_status(item.status.as_deref());
                let arguments: Value = item
                    .arguments
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or(Value::Object(Default::default()));
                messages.push(UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::McpCall {
                        id,
                        server_label: item.server_label.unwrap_or_default(),
                        tool_name: item.tool_name.or(item.name).unwrap_or_default(),
                        arguments,
                        result: item.result,
                        status,
                    }],
                ));
            }
            "code_interpreter_call" => {
                let id = item.id.unwrap_or_default();
                let status = parse_builtin_status(item.status.as_deref());
                messages.push(UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::CodeExecution {
                        id,
                        code: item.code,
                        output: item.output,
                        status,
                    }],
                ));
            }
            // Skip unknown item types
            _ => {}
        }
    }

    messages
}

/// Parse Responses API content field (string or content parts array).
fn parse_responses_content(content: Option<Value>) -> Vec<ContentBlock> {
    match content {
        Some(Value::String(s)) => vec![ContentBlock::Text {
            text: s,
            cache_control: None,
            annotations: None,
        }],
        Some(Value::Array(arr)) => {
            arr.into_iter()
                .filter_map(|part| {
                    let part_type = part.get("type")?.as_str()?;
                    match part_type {
                        "input_text" | "output_text" | "text" => {
                            let text = part.get("text")?.as_str()?.to_string();
                            Some(ContentBlock::Text {
                                text,
                                cache_control: None,
                                annotations: None,
                            })
                        }
                        "input_image" | "image" => part
                            .get("image_url")
                            .and_then(|u| u.as_str())
                            .map(|url| ContentBlock::Image {
                                source: ImageSource::Url {
                                    url: url.to_string(),
                                },
                            }),
                        "input_audio" | "audio" => {
                            let data = part.get("data")?.as_str()?.to_string();
                            let format = part
                                .get("format")
                                .and_then(|f| f.as_str())
                                .map(|f| f.to_string());
                            Some(ContentBlock::Audio {
                                source: AudioSource::Base64 {
                                    data,
                                    media_type: None,
                                },
                                format,
                            })
                        }
                        "input_file" | "file" => {
                            // Try inline base64 data first, then URL
                            if let Some(data) = part.get("data").and_then(|d| d.as_str()) {
                                let media_type = part
                                    .get("mime_type")
                                    .and_then(|m| m.as_str())
                                    .map(|m| m.to_string());
                                let title = part
                                    .get("filename")
                                    .and_then(|f| f.as_str())
                                    .map(|f| f.to_string());
                                Some(ContentBlock::Document {
                                    source: DocumentSource::Base64 {
                                        data: data.to_string(),
                                        media_type: media_type.clone(),
                                    },
                                    title,
                                    media_type,
                                })
                            } else if let Some(url) = part.get("url").and_then(|u| u.as_str()) {
                                let title = part
                                    .get("filename")
                                    .and_then(|f| f.as_str())
                                    .map(|f| f.to_string());
                                let media_type = part
                                    .get("mime_type")
                                    .and_then(|m| m.as_str())
                                    .map(|m| m.to_string());
                                Some(ContentBlock::Document {
                                    source: DocumentSource::Url {
                                        url: url.to_string(),
                                    },
                                    title,
                                    media_type,
                                })
                            } else {
                                None
                            }
                        }
                        _ => None,
                    }
                })
                .collect()
        }
        _ => vec![],
    }
}

/// Convert a Responses API tool definition → ToolDefinition.
fn convert_responses_tool(v: Value) -> Option<ToolDefinition> {
    let tool_type = v.get("type")?.as_str()?;
    match tool_type {
        "function" => {
            let name = v.get("name")?.as_str()?.to_string();
            let description = v
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string();
            let parameters = v
                .get("parameters")
                .cloned()
                .unwrap_or(Value::Object(Default::default()));
            let strict = v.get("strict").and_then(|s| s.as_bool());
            Some(ToolDefinition::Function {
                name,
                description,
                parameters,
                strict,
                cache_control: None,
            })
        }
        "web_search_preview" | "web_search" => {
            let search_context_size = v
                .get("search_context_size")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            Some(ToolDefinition::WebSearch {
                search_context_size,
            })
        }
        "file_search" => {
            let ids = v
                .get("vector_store_ids")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            Some(ToolDefinition::FileSearch {
                vector_store_ids: ids,
            })
        }
        "code_interpreter" => Some(ToolDefinition::CodeInterpreter {}),
        "mcp" => {
            let server_label = v.get("server_label")?.as_str()?.to_string();
            let server_url = v.get("server_url")?.as_str()?.to_string();
            let require_approval = v
                .get("require_approval")
                .and_then(|r| r.as_str())
                .map(|s| s.to_string());
            Some(ToolDefinition::Mcp {
                server_label,
                server_url,
                require_approval,
            })
        }
        "computer_use" | "computer_use_preview" => {
            let environment = v
                .get("environment")
                .and_then(|e| e.as_str())
                .unwrap_or("browser")
                .to_string();
            Some(ToolDefinition::ComputerUse { environment })
        }
        _ => None,
    }
}

/// Convert UniversalResponse → Responses API format JSON.
///
/// Returns the JSON value and a report of any dropped content blocks.
pub fn to_responses_response(
    resp: &UniversalResponse,
    policy: ConversionPolicy,
) -> Result<(Value, ConversionReport), crate::ProviderError> {
    let mut report = ConversionReport::default();
    let mut output = Vec::new();

    // Group text blocks into a single message Item
    let mut text_parts: Vec<Value> = Vec::new();

    for block in &resp.content {
        match block {
            ContentBlock::Text {
                text, annotations, ..
            } => {
                let mut part = serde_json::json!({
                    "type": "output_text",
                    "text": text,
                });
                if let Some(anns) = annotations {
                    part["annotations"] =
                        serde_json::to_value(anns).unwrap_or(Value::Array(vec![]));
                }
                text_parts.push(part);
            }
            ContentBlock::Thinking {
                thinking, summary, ..
            } => {
                // Flush text parts before reasoning
                flush_text_message(&mut text_parts, &mut output);

                let mut item = serde_json::json!({
                    "type": "reasoning",
                    "id": format!("rs_{}", output.len()),
                });
                if let Some(s) = summary {
                    item["summary"] = serde_json::json!([{
                        "type": "summary_text",
                        "text": s,
                    }]);
                } else if !thinking.is_empty() {
                    // Use thinking text as summary if no explicit summary
                    item["summary"] = serde_json::json!([{
                        "type": "summary_text",
                        "text": thinking,
                    }]);
                }
                output.push(item);
            }
            ContentBlock::ToolUse { id, name, input } => {
                flush_text_message(&mut text_parts, &mut output);
                output.push(serde_json::json!({
                    "type": "function_call",
                    "id": id,
                    "call_id": id,
                    "name": name,
                    "arguments": input.to_string(),
                }));
            }
            ContentBlock::WebSearchCall {
                id,
                query,
                status,
                results,
                ..
            } => {
                flush_text_message(&mut text_parts, &mut output);
                let mut item = serde_json::json!({
                    "type": "web_search_call",
                    "id": id,
                    "status": status,
                });
                if let Some(q) = query {
                    item["query"] = Value::String(q.clone());
                }
                if let Some(r) = results {
                    item["results"] = serde_json::to_value(r).unwrap_or(Value::Array(vec![]));
                }
                output.push(item);
            }
            ContentBlock::FileSearchCall {
                id,
                queries,
                status,
                results,
                ..
            } => {
                flush_text_message(&mut text_parts, &mut output);
                let mut item = serde_json::json!({
                    "type": "file_search_call",
                    "id": id,
                    "status": status,
                });
                if let Some(q) = queries {
                    item["queries"] = serde_json::to_value(q).unwrap_or(Value::Array(vec![]));
                }
                if let Some(r) = results {
                    item["results"] = serde_json::to_value(r).unwrap_or(Value::Array(vec![]));
                }
                output.push(item);
            }
            ContentBlock::McpCall {
                id,
                server_label,
                tool_name,
                arguments,
                result,
                status,
            } => {
                flush_text_message(&mut text_parts, &mut output);
                let mut item = serde_json::json!({
                    "type": "mcp_call",
                    "id": id,
                    "server_label": server_label,
                    "tool_name": tool_name,
                    "arguments": arguments.to_string(),
                    "status": builtin_status_str(status),
                });
                if let Some(r) = result {
                    item["result"] = r.clone();
                }
                output.push(item);
            }
            ContentBlock::CodeExecution {
                id,
                code,
                output: exec_output,
                status,
            } => {
                flush_text_message(&mut text_parts, &mut output);
                let mut item = serde_json::json!({
                    "type": "code_interpreter_call",
                    "id": id,
                    "status": builtin_status_str(status),
                });
                if let Some(c) = code {
                    item["code"] = Value::String(c.clone());
                }
                if let Some(o) = exec_output {
                    item["output"] = Value::String(o.clone());
                }
                output.push(item);
            }
            // Other block types not representable in Responses API
            other => {
                record_drop(
                    other.type_name(),
                    "not representable in Responses API format",
                    policy,
                    &mut report,
                )?;
            }
        }
    }

    // Flush remaining text
    flush_text_message(&mut text_parts, &mut output);

    // Map stop_reason → status
    let status = match resp.stop_reason {
        Some(StopReason::Stop) | Some(StopReason::ToolUse) => "completed",
        Some(StopReason::MaxTokens) => "incomplete",
        Some(StopReason::ContentFilter) | Some(StopReason::Error) => "failed",
        None => "completed",
    };

    let mut json = serde_json::json!({
        "id": resp.id,
        "object": "response",
        "model": resp.model,
        "output": output,
        "status": status,
        "usage": {
            "input_tokens": resp.usage.input_tokens,
            "output_tokens": resp.usage.output_tokens,
            "total_tokens": resp.usage.total_tokens(),
        },
    });
    if let Some(ts) = resp.created_at {
        json["created_at"] = Value::from(ts);
    }
    Ok((json, report))
}

/// Map BuiltinToolStatus to Responses API status string.
fn builtin_status_str(status: &BuiltinToolStatus) -> &'static str {
    match status {
        BuiltinToolStatus::Completed => "completed",
        BuiltinToolStatus::Failed => "failed",
        BuiltinToolStatus::InProgress => "in_progress",
    }
}

/// Flush accumulated text parts into a message output Item.
fn flush_text_message(text_parts: &mut Vec<Value>, output: &mut Vec<Value>) {
    if text_parts.is_empty() {
        return;
    }
    let content: Vec<Value> = std::mem::take(text_parts);
    output.push(serde_json::json!({
        "type": "message",
        "role": "assistant",
        "content": content,
    }));
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Responses API: outbound request serialization + response parsing
// (gateway → upstream provider using Responses API format)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Serialize UniversalRequest to Responses API request body.
///
/// Used by ResponsesApi adapter and DynamicForwarder when provider_type == "responses".
pub fn to_responses_request_body(req: &UniversalRequest) -> Result<Vec<u8>, serde_json::Error> {
    let mut body = serde_json::json!({
        "model": req.model,
        "input": build_responses_input(&req.messages),
    });

    // system blocks → instructions
    if let Some(ref sys) = req.system {
        let text: Vec<&str> = sys
            .iter()
            .filter_map(|b| match b {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        if !text.is_empty() {
            body["instructions"] = Value::String(text.join("\n"));
        }
    }

    // Optional fields
    if let Some(max) = req.max_tokens {
        body["max_output_tokens"] = Value::from(max);
    }
    if let Some(t) = req.temperature {
        body["temperature"] = serde_json::json!(t);
    }
    if let Some(t) = req.top_p {
        body["top_p"] = serde_json::json!(t);
    }
    if req.stream {
        body["stream"] = Value::Bool(true);
    }
    if let Some(ref prev) = req.previous_response_id {
        body["previous_response_id"] = Value::String(prev.clone());
    }
    if let Some(store) = req.store {
        body["store"] = Value::Bool(store);
    }

    // tools → Responses API tool format
    if let Some(ref tools) = req.tools {
        let tool_values: Vec<Value> = tools.iter().filter_map(tool_to_responses_value).collect();
        if !tool_values.is_empty() {
            body["tools"] = Value::Array(tool_values);
        }
    }

    // thinking → reasoning
    if let Some(ref thinking) = req.thinking {
        if thinking.enabled {
            let effort = match thinking.budget_tokens {
                Some(b) if b >= 12000 => "high",
                Some(b) if b >= 6000 => "medium",
                _ => "low",
            };
            body["reasoning"] = serde_json::json!({"effort": effort});
        }
    }

    // response_format → text.format
    if let Some(ref rf) = req.response_format {
        use crate::ResponseFormatSpec;
        match rf {
            ResponseFormatSpec::Text => {
                body["text"] = serde_json::json!({"format": {"type": "text"}});
            }
            ResponseFormatSpec::JsonObject => {
                body["text"] = serde_json::json!({"format": {"type": "json_object"}});
            }
            ResponseFormatSpec::JsonSchema {
                name,
                schema,
                strict,
            } => {
                body["text"] = serde_json::json!({"format": {
                    "type": "json_schema",
                    "name": name,
                    "schema": schema,
                    "strict": strict,
                }});
            }
        }
    }

    // seed (Responses API supports it directly)
    if let Some(seed) = req.seed {
        body["seed"] = Value::from(seed);
    }

    // Merge provider_params into body.
    merge_provider_params(&mut body, &req.provider_params);

    serde_json::to_vec(&body)
}

/// Build Responses API input items from messages.
///
/// Each ContentBlock within a message becomes a separate input item. This means
/// a single UniversalMessage with multiple text blocks produces multiple
/// `{"type":"message"}` items. This is intentional for tool-use round-trips
/// (ToolUse -> function_call, ToolResult -> function_call_output), but can
/// fragment plain conversation context. A full fix would require grouping
/// adjacent text blocks from the same message into a single input item, which
/// needs significant restructuring of the item generation logic.
fn build_responses_input(messages: &[UniversalMessage]) -> Value {
    let items: Vec<Value> = messages
        .iter()
        .flat_map(|msg| {
            // Check if message has tool-specific blocks
            msg.content.iter().filter_map(move |block| match block {
                ContentBlock::Text { text, .. } => {
                    let role = match msg.role {
                        Role::User | Role::Tool => "user",
                        Role::Assistant => "assistant",
                        Role::System => "system",
                    };
                    Some(serde_json::json!({
                        "type": "message",
                        "role": role,
                        "content": text,
                    }))
                }
                ContentBlock::ToolUse { id, name, input } => Some(serde_json::json!({
                    "type": "function_call",
                    "id": id,
                    "call_id": id,
                    "name": name,
                    "arguments": input.to_string(),
                })),
                ContentBlock::ToolResult {
                    tool_use_id,
                    content,
                    ..
                } => {
                    let output_text = content
                        .iter()
                        .filter_map(|c| match c {
                            ToolResultContent::Text { text } => Some(text.as_str()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("");
                    Some(serde_json::json!({
                        "type": "function_call_output",
                        "call_id": tool_use_id,
                        "output": output_text,
                    }))
                }
                ContentBlock::Thinking {
                    thinking, summary, ..
                } => {
                    let mut item = serde_json::json!({"type": "reasoning"});
                    if let Some(s) = summary {
                        item["summary"] = serde_json::json!([{"type": "summary_text", "text": s}]);
                    } else if !thinking.is_empty() {
                        item["summary"] =
                            serde_json::json!([{"type": "summary_text", "text": thinking}]);
                    }
                    Some(item)
                }
                ContentBlock::WebSearchCall {
                    id,
                    query,
                    results,
                    status,
                } => {
                    let mut item = serde_json::json!({
                        "type": "web_search_call",
                        "id": id,
                        "status": builtin_status_str(status),
                    });
                    if let Some(q) = query {
                        item["query"] = Value::String(q.clone());
                    }
                    if let Some(r) = results {
                        item["results"] = serde_json::to_value(r).unwrap_or(Value::Array(vec![]));
                    }
                    Some(item)
                }
                ContentBlock::FileSearchCall {
                    id,
                    queries,
                    results,
                    status,
                } => {
                    let mut item = serde_json::json!({
                        "type": "file_search_call",
                        "id": id,
                        "status": builtin_status_str(status),
                    });
                    if let Some(q) = queries {
                        item["queries"] = serde_json::to_value(q).unwrap_or(Value::Array(vec![]));
                    }
                    if let Some(r) = results {
                        item["results"] = serde_json::to_value(r).unwrap_or(Value::Array(vec![]));
                    }
                    Some(item)
                }
                ContentBlock::McpCall {
                    id,
                    server_label,
                    tool_name,
                    arguments,
                    result,
                    status,
                } => {
                    let mut item = serde_json::json!({
                        "type": "mcp_call",
                        "id": id,
                        "server_label": server_label,
                        "tool_name": tool_name,
                        "arguments": arguments.to_string(),
                        "status": builtin_status_str(status),
                    });
                    if let Some(r) = result {
                        item["result"] = r.clone();
                    }
                    Some(item)
                }
                ContentBlock::CodeExecution {
                    id,
                    code,
                    output: exec_output,
                    status,
                } => {
                    let mut item = serde_json::json!({
                        "type": "code_interpreter_call",
                        "id": id,
                        "status": builtin_status_str(status),
                    });
                    if let Some(c) = code {
                        item["code"] = Value::String(c.clone());
                    }
                    if let Some(o) = exec_output {
                        item["output"] = Value::String(o.clone());
                    }
                    Some(item)
                }
                // Other block types (Image, Audio, Document) not representable
                // in Responses input format. Request-path conversion — ConversionPolicy
                // is not applied here (only governs response-path conversions).
                _ => None,
            })
        })
        .collect();

    Value::Array(items)
}

/// Convert ToolDefinition → Responses API tool JSON.
fn tool_to_responses_value(tool: &ToolDefinition) -> Option<Value> {
    match tool {
        ToolDefinition::Function {
            name,
            description,
            parameters,
            strict,
            ..
        } => {
            let mut v = serde_json::json!({
                "type": "function",
                "name": name,
                "description": description,
                "parameters": parameters,
            });
            if let Some(s) = strict {
                v["strict"] = Value::Bool(*s);
            }
            Some(v)
        }
        ToolDefinition::WebSearch {
            search_context_size,
        } => {
            let mut v = serde_json::json!({"type": "web_search_preview"});
            if let Some(ref size) = search_context_size {
                v["search_context_size"] = Value::String(size.clone());
            }
            Some(v)
        }
        ToolDefinition::FileSearch { vector_store_ids } => Some(serde_json::json!({
            "type": "file_search",
            "vector_store_ids": vector_store_ids,
        })),
        ToolDefinition::CodeInterpreter { .. } => Some(serde_json::json!({
            "type": "code_interpreter",
        })),
        ToolDefinition::Mcp {
            server_label,
            server_url,
            require_approval,
        } => {
            let mut v = serde_json::json!({
                "type": "mcp",
                "server_label": server_label,
                "server_url": server_url,
            });
            if let Some(ref approval) = require_approval {
                v["require_approval"] = Value::String(approval.clone());
            }
            Some(v)
        }
        ToolDefinition::ComputerUse { environment } => Some(serde_json::json!({
            "type": "computer_use_preview",
            "environment": environment,
        })),
    }
}

/// Parse Responses API response body → UniversalResponse.
///
/// Reverse of to_responses_response(). Used when upstream provider returns
/// Responses API format (provider_type == "responses").
pub fn parse_responses_response(body: &[u8]) -> Result<UniversalResponse, serde_json::Error> {
    let raw: ResponsesResponseRaw = serde_json::from_slice(body)?;
    Ok(raw.into_unified())
}

// ── Raw types for parsing Responses API response ──

#[derive(Deserialize)]
struct ResponsesResponseRaw {
    id: String,
    model: String,
    output: Vec<ResponsesOutputItem>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    usage: Option<ResponsesUsageRaw>,
    #[serde(default)]
    created_at: Option<u64>,
}

#[derive(Deserialize)]
struct ResponsesOutputItem {
    #[serde(rename = "type")]
    item_type: String,
    // message fields
    #[serde(default)]
    content: Option<Vec<ResponsesContentPart>>,
    // function_call fields
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    call_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
    // reasoning fields
    #[serde(default)]
    summary: Option<Vec<ResponsesSummaryPart>>,
    // web_search_call fields
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    results: Option<Vec<Value>>,
    // file_search_call fields
    #[serde(default)]
    queries: Option<Vec<String>>,
    // mcp_call fields
    #[serde(default)]
    server_label: Option<String>,
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    result: Option<Value>,
    // code execution fields
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    output: Option<String>,
}

#[derive(Deserialize)]
struct ResponsesContentPart {
    #[serde(rename = "type")]
    part_type: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    annotations: Option<Vec<Annotation>>,
}

#[derive(Deserialize)]
struct ResponsesSummaryPart {
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct ResponsesUsageRaw {
    #[serde(default)]
    input_tokens: u32,
    #[serde(default)]
    output_tokens: u32,
}

/// Map Responses API status string to BuiltinToolStatus.
fn parse_builtin_status(s: Option<&str>) -> BuiltinToolStatus {
    match s {
        Some("completed") => BuiltinToolStatus::Completed,
        Some("failed") => BuiltinToolStatus::Failed,
        Some("in_progress") => BuiltinToolStatus::InProgress,
        _ => BuiltinToolStatus::Completed,
    }
}

impl ResponsesResponseRaw {
    fn into_unified(self) -> UniversalResponse {
        let mut content = Vec::new();

        for item in self.output {
            match item.item_type.as_str() {
                "message" => {
                    if let Some(parts) = item.content {
                        for part in parts {
                            if part.part_type == "output_text" || part.part_type == "text" {
                                content.push(ContentBlock::Text {
                                    text: part.text.unwrap_or_default(),
                                    cache_control: None,
                                    annotations: part.annotations,
                                });
                            }
                        }
                    }
                }
                "function_call" => {
                    let id = item.call_id.or(item.id).unwrap_or_default();
                    let name = item.name.unwrap_or_default();
                    let input: Value = item
                        .arguments
                        .as_deref()
                        .and_then(|s| serde_json::from_str(s).ok())
                        .unwrap_or(Value::Object(Default::default()));
                    content.push(ContentBlock::ToolUse { id, name, input });
                }
                "reasoning" => {
                    let summary_text = item
                        .summary
                        .as_ref()
                        .and_then(|parts| parts.first())
                        .and_then(|p| p.text.clone());
                    content.push(ContentBlock::Thinking {
                        thinking: summary_text.clone().unwrap_or_default(),
                        signature: None,
                        summary: summary_text,
                        redacted: false,
                    });
                }
                "web_search_call" => {
                    let id = item.id.unwrap_or_default();
                    let status = parse_builtin_status(item.status.as_deref());
                    let results = item.results.map(|arr| {
                        arr.into_iter()
                            .filter_map(|v| serde_json::from_value(v).ok())
                            .collect()
                    });
                    content.push(ContentBlock::WebSearchCall {
                        id,
                        query: item.query,
                        results,
                        status,
                    });
                }
                "file_search_call" => {
                    let id = item.id.unwrap_or_default();
                    let status = parse_builtin_status(item.status.as_deref());
                    let results = item.results.map(|arr| {
                        arr.into_iter()
                            .filter_map(|v| serde_json::from_value(v).ok())
                            .collect()
                    });
                    content.push(ContentBlock::FileSearchCall {
                        id,
                        queries: item.queries,
                        results,
                        status,
                    });
                }
                "mcp_call" | "mcp_call_in_progress" => {
                    let id = item.id.unwrap_or_default();
                    let status = parse_builtin_status(item.status.as_deref());
                    let arguments: Value = item
                        .arguments
                        .as_deref()
                        .and_then(|s| serde_json::from_str(s).ok())
                        .unwrap_or(Value::Object(Default::default()));
                    content.push(ContentBlock::McpCall {
                        id,
                        server_label: item.server_label.unwrap_or_default(),
                        tool_name: item.tool_name.or(item.name).unwrap_or_default(),
                        arguments,
                        result: item.result,
                        status,
                    });
                }
                "code_interpreter_call" => {
                    let id = item.id.unwrap_or_default();
                    let status = parse_builtin_status(item.status.as_deref());
                    content.push(ContentBlock::CodeExecution {
                        id,
                        code: item.code,
                        output: item.output,
                        status,
                    });
                }
                _ => {}
            }
        }

        let stop_reason = self.status.as_deref().map(|s| match s {
            "completed" => StopReason::Stop,
            "incomplete" => StopReason::MaxTokens,
            "failed" => StopReason::Error,
            _ => StopReason::Stop,
        });

        // Count web search calls for billing.
        let search_count = content
            .iter()
            .filter(|b| matches!(b, ContentBlock::WebSearchCall { .. }))
            .count();
        let search_queries = if search_count > 0 {
            Some(search_count as u32)
        } else {
            None
        };

        let usage = self
            .usage
            .map(|u| Usage {
                input_tokens: u.input_tokens,
                output_tokens: u.output_tokens,
                search_queries,
                ..Default::default()
            })
            .unwrap_or_default();

        UniversalResponse {
            id: self.id,
            model: self.model,
            content,
            stop_reason,
            usage,
            created_at: self.created_at,
            status: Some(ResponseStatus::Completed),
            provider_metadata: None,
            ..Default::default()
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Anthropic Messages API: request parsing + response serialization
// (client → gateway using Anthropic format)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Anthropic Messages API request wire format.
#[derive(Deserialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<AnthropicMessageRaw>,
    #[serde(default)]
    system: Option<AnthropicSystemRaw>,
    #[serde(default)]
    max_tokens: Option<u32>,
    #[serde(default)]
    temperature: Option<f32>,
    #[serde(default)]
    top_p: Option<f32>,
    #[serde(default)]
    stream: Option<bool>,
    #[serde(default)]
    tools: Option<Vec<Value>>,
    #[serde(default)]
    stop_sequences: Option<Vec<String>>,
    #[serde(default)]
    thinking: Option<AnthropicThinkingConfig>,
}

/// Anthropic system can be a string or array of content blocks.
#[derive(Deserialize)]
#[serde(untagged)]
enum AnthropicSystemRaw {
    Text(String),
    Blocks(Vec<AnthropicContentBlockRaw>),
}

/// Anthropic thinking config.
#[derive(Deserialize)]
struct AnthropicThinkingConfig {
    #[serde(rename = "type")]
    #[allow(dead_code)]
    config_type: Option<String>,
    #[serde(default)]
    budget_tokens: Option<u32>,
}

/// An Anthropic Messages API message.
#[derive(Deserialize)]
struct AnthropicMessageRaw {
    role: String,
    content: AnthropicContentRaw,
}

/// Anthropic message content: string or array of content blocks.
#[derive(Deserialize)]
#[serde(untagged)]
enum AnthropicContentRaw {
    Text(String),
    Blocks(Vec<AnthropicContentBlockRaw>),
}

/// A single Anthropic content block (flat struct, dispatched by `type`).
#[derive(Deserialize)]
struct AnthropicContentBlockRaw {
    #[serde(rename = "type")]
    block_type: String,
    // text block
    #[serde(default)]
    text: Option<String>,
    // thinking block
    #[serde(default)]
    thinking: Option<String>,
    #[serde(default)]
    signature: Option<String>,
    // tool_use block
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    input: Option<Value>,
    // tool_result block
    #[serde(default)]
    tool_use_id: Option<String>,
    #[serde(default)]
    content: Option<Value>,
    #[serde(default)]
    is_error: Option<bool>,
    // image / document block
    #[serde(default)]
    source: Option<Value>,
    // document block
    #[serde(default)]
    title: Option<String>,
    // cache_control
    #[serde(default)]
    cache_control: Option<CacheControl>,
}

/// Parse an Anthropic Messages API request body into UniversalRequest.
pub fn parse_anthropic_request(body: &[u8]) -> Result<UniversalRequest, serde_json::Error> {
    let raw: AnthropicRequest = serde_json::from_slice(body)?;

    // Convert system
    let system = raw.system.map(|sys| match sys {
        AnthropicSystemRaw::Text(text) => vec![ContentBlock::Text {
            text,
            cache_control: None,
            annotations: None,
        }],
        AnthropicSystemRaw::Blocks(blocks) => blocks
            .into_iter()
            .filter_map(anthropic_block_to_content_block)
            .collect(),
    });

    // Convert messages
    let messages: Vec<UniversalMessage> = raw
        .messages
        .into_iter()
        .map(|msg| {
            let role = match msg.role.as_str() {
                "user" => Role::User,
                "assistant" => Role::Assistant,
                _ => Role::User,
            };
            let blocks = match msg.content {
                AnthropicContentRaw::Text(text) => vec![ContentBlock::Text {
                    text,
                    cache_control: None,
                    annotations: None,
                }],
                AnthropicContentRaw::Blocks(blocks) => blocks
                    .into_iter()
                    .filter_map(anthropic_block_to_content_block)
                    .collect(),
            };
            UniversalMessage::with_blocks(role, blocks)
        })
        .collect();

    // Convert tools
    let tools = raw.tools.map(|tool_values| {
        tool_values
            .into_iter()
            .filter_map(convert_anthropic_tool)
            .collect()
    });

    // Convert thinking config
    let thinking = raw.thinking.map(|t| ThinkingConfig {
        enabled: true,
        budget_tokens: t.budget_tokens,
    });

    Ok(UniversalRequest {
        model: raw.model,
        messages,
        system,
        tools,
        max_tokens: raw.max_tokens,
        temperature: raw.temperature,
        top_p: raw.top_p,
        stream: raw.stream.unwrap_or(false),
        stop: raw.stop_sequences,
        thinking,
        ..Default::default()
    })
}

/// Convert an Anthropic content block to a ContentBlock.
fn anthropic_block_to_content_block(block: AnthropicContentBlockRaw) -> Option<ContentBlock> {
    match block.block_type.as_str() {
        "text" => Some(ContentBlock::Text {
            text: block.text.unwrap_or_default(),
            cache_control: block.cache_control,
            annotations: None,
        }),
        "thinking" => Some(ContentBlock::Thinking {
            thinking: block.thinking.unwrap_or_default(),
            signature: block.signature,
            summary: None,
            redacted: false,
        }),
        "tool_use" => Some(ContentBlock::ToolUse {
            id: block.id.unwrap_or_default(),
            name: block.name.unwrap_or_default(),
            input: block.input.unwrap_or(Value::Object(Default::default())),
        }),
        "tool_result" => {
            let tool_use_id = block.tool_use_id.unwrap_or_default();
            let content = match block.content {
                Some(Value::String(s)) => vec![ToolResultContent::Text { text: s }],
                Some(Value::Array(arr)) => arr
                    .into_iter()
                    .filter_map(|v| {
                        let t = v.get("type")?.as_str()?;
                        match t {
                            "text" => {
                                let text = v.get("text")?.as_str()?.to_string();
                                Some(ToolResultContent::Text { text })
                            }
                            "image" => {
                                let src = v.get("source")?;
                                let source_type = src.get("type")?.as_str()?;
                                match source_type {
                                    "base64" => {
                                        let data = src.get("data")?.as_str()?.to_string();
                                        let media_type = src
                                            .get("media_type")
                                            .and_then(|m| m.as_str())
                                            .map(|s| s.to_string());
                                        Some(ToolResultContent::Image {
                                            source: ImageSource::Base64 { data, media_type },
                                        })
                                    }
                                    _ => None,
                                }
                            }
                            _ => None,
                        }
                    })
                    .collect(),
                _ => vec![],
            };
            Some(ContentBlock::ToolResult {
                tool_use_id,
                content,
                is_error: block.is_error,
            })
        }
        "image" => {
            let src = block.source?;
            let source_type = src.get("type")?.as_str()?;
            match source_type {
                "base64" => {
                    let data = src.get("data")?.as_str()?.to_string();
                    let media_type = src
                        .get("media_type")
                        .and_then(|m| m.as_str())
                        .map(|s| s.to_string());
                    Some(ContentBlock::Image {
                        source: ImageSource::Base64 { data, media_type },
                    })
                }
                "url" => {
                    let url = src.get("url")?.as_str()?.to_string();
                    Some(ContentBlock::Image {
                        source: ImageSource::Url { url },
                    })
                }
                _ => None,
            }
        }
        "document" => {
            let src = block.source?;
            let source_type = src.get("type")?.as_str()?;
            let media_type = src
                .get("media_type")
                .and_then(|m| m.as_str())
                .map(|s| s.to_string());
            let title = block.title;
            match source_type {
                "base64" => {
                    let data = src.get("data")?.as_str()?.to_string();
                    Some(ContentBlock::Document {
                        source: DocumentSource::Base64 {
                            data,
                            media_type: media_type.clone(),
                        },
                        title,
                        media_type,
                    })
                }
                "url" => {
                    let url = src.get("url")?.as_str()?.to_string();
                    Some(ContentBlock::Document {
                        source: DocumentSource::Url { url },
                        title,
                        media_type,
                    })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Convert an Anthropic tool definition → ToolDefinition.
fn convert_anthropic_tool(v: Value) -> Option<ToolDefinition> {
    let name = v.get("name")?.as_str()?.to_string();
    let description = v
        .get("description")
        .and_then(|d| d.as_str())
        .unwrap_or("")
        .to_string();
    let parameters = v
        .get("input_schema")
        .cloned()
        .unwrap_or(Value::Object(Default::default()));
    let cache_control = v
        .get("cache_control")
        .and_then(|c| serde_json::from_value(c.clone()).ok());
    Some(ToolDefinition::Function {
        name,
        description,
        parameters,
        strict: None,
        cache_control,
    })
}

// ── Anthropic Messages outbound response serialization ──

/// Convert a UniversalResponse to Anthropic Messages API JSON format.
///
/// Returns the JSON value and a report of any dropped content blocks.
pub fn to_anthropic_response(
    resp: &UniversalResponse,
    policy: ConversionPolicy,
) -> Result<(Value, ConversionReport), crate::ProviderError> {
    let mut report = ConversionReport::default();
    let mut content: Vec<Value> = Vec::new();

    for block in &resp.content {
        match block {
            ContentBlock::Text {
                text,
                cache_control,
                ..
            } => {
                let mut v = serde_json::json!({"type": "text", "text": text});
                if let Some(cc) = cache_control {
                    v["cache_control"] = serde_json::to_value(cc).unwrap_or_default();
                }
                content.push(v);
            }
            ContentBlock::Thinking {
                thinking,
                signature,
                ..
            } => {
                let mut v = serde_json::json!({"type": "thinking", "thinking": thinking});
                if let Some(sig) = signature {
                    v["signature"] = Value::String(sig.clone());
                }
                content.push(v);
            }
            ContentBlock::ToolUse { id, name, input } => {
                content.push(serde_json::json!({
                    "type": "tool_use",
                    "id": id,
                    "name": name,
                    "input": input,
                }));
            }
            ContentBlock::ToolResult {
                tool_use_id,
                content: result_blocks,
                is_error,
            } => {
                let result_content: Vec<Value> = result_blocks
                    .iter()
                    .map(|c| match c {
                        ToolResultContent::Text { text } => {
                            serde_json::json!({"type": "text", "text": text})
                        }
                        ToolResultContent::Image {
                            source: ImageSource::Base64 { data, media_type },
                        } => serde_json::json!({
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "data": data,
                                "media_type": media_type.as_deref().unwrap_or("image/png"),
                            }
                        }),
                        ToolResultContent::Image {
                            source: ImageSource::Url { url },
                        } => serde_json::json!({
                            "type": "image",
                            "source": {"type": "url", "url": url}
                        }),
                    })
                    .collect();
                let mut v = serde_json::json!({
                    "type": "tool_result",
                    "tool_use_id": tool_use_id,
                    "content": result_content,
                });
                if let Some(true) = is_error {
                    v["is_error"] = Value::Bool(true);
                }
                content.push(v);
            }
            ContentBlock::Image {
                source: ImageSource::Base64 { data, media_type },
            } => {
                content.push(serde_json::json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "data": data,
                        "media_type": media_type.as_deref().unwrap_or("image/png"),
                    }
                }));
            }
            ContentBlock::Image {
                source: ImageSource::Url { url },
            } => {
                content.push(serde_json::json!({
                    "type": "image",
                    "source": {"type": "url", "url": url}
                }));
            }
            ContentBlock::Document {
                source,
                title,
                media_type,
            } => {
                let src = match source {
                    DocumentSource::Base64 {
                        data,
                        media_type: src_mt,
                    } => serde_json::json!({
                        "type": "base64",
                        "data": data,
                        "media_type": src_mt.as_deref()
                            .or(media_type.as_deref())
                            .unwrap_or("application/pdf"),
                    }),
                    DocumentSource::Url { url } => serde_json::json!({
                        "type": "url",
                        "url": url,
                    }),
                };
                let mut v = serde_json::json!({
                    "type": "document",
                    "source": src,
                });
                if let Some(t) = title {
                    v["title"] = Value::String(t.clone());
                }
                content.push(v);
            }
            other => {
                record_drop(
                    other.type_name(),
                    "not representable in Anthropic format",
                    policy,
                    &mut report,
                )?;
            }
        }
    }

    let stop_reason = resp.stop_reason.map(|s| match s {
        StopReason::Stop => "end_turn",
        StopReason::MaxTokens => "max_tokens",
        StopReason::ToolUse => "tool_use",
        StopReason::ContentFilter => "content_filter",
        StopReason::Error => "error",
    });

    let mut usage = serde_json::json!({
        "input_tokens": resp.usage.input_tokens,
        "output_tokens": resp.usage.output_tokens,
    });
    if let Some(cc) = resp.usage.cache_creation_tokens {
        usage["cache_creation_input_tokens"] = Value::from(cc);
    }
    if let Some(cr) = resp.usage.cache_read_tokens {
        usage["cache_read_input_tokens"] = Value::from(cr);
    }

    Ok((
        serde_json::json!({
            "id": resp.id,
            "type": "message",
            "role": "assistant",
            "content": content,
            "model": resp.model,
            "stop_reason": stop_reason,
            "stop_sequence": null,
            "usage": usage,
        }),
        report,
    ))
}

/// Wrap a UniversalResponse in the Orthic Native envelope.
///
/// Adds `orthic_version` and `object` fields for protocol identity.
/// Returns `Err` if the response cannot be serialized (should never happen).
pub fn to_native_response(resp: &UniversalResponse) -> Result<Value, crate::ProviderError> {
    let mut val = serde_json::to_value(resp).map_err(|e| {
        crate::ProviderError::Request(format!("failed to serialize native response: {e}"))
    })?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "orthic_version".into(),
            Value::String(ORTHIC_API_VERSION.into()),
        );
        obj.insert("object".into(), Value::String("orthic.response".into()));
    }
    Ok(val)
}

/// Serialize a UniversalRequest into Anthropic Messages API wire format.
///
/// Converts system blocks (with cache_control), messages, tools, thinking config,
/// and generation parameters into the Anthropic native format.
pub fn to_anthropic_request_body(req: &UniversalRequest) -> Result<Vec<u8>, serde_json::Error> {
    let mut body = serde_json::Map::new();

    body.insert("model".into(), Value::String(req.model.clone()));

    // System: top-level system field + system-role messages → Anthropic system array
    let mut system_blocks = Vec::new();
    if let Some(ref sys) = req.system {
        for block in sys {
            if let Some(v) = content_block_to_anthropic(block) {
                system_blocks.push(v);
            }
        }
    }
    for msg in &req.messages {
        if msg.role == Role::System {
            for block in &msg.content {
                if let Some(v) = content_block_to_anthropic(block) {
                    system_blocks.push(v);
                }
            }
        }
    }
    if !system_blocks.is_empty() {
        body.insert("system".into(), Value::Array(system_blocks));
    }

    // Messages (skip system-role)
    let messages: Vec<Value> = req
        .messages
        .iter()
        .filter(|m| m.role != Role::System)
        .map(|msg| {
            let role = match msg.role {
                Role::User => "user",
                Role::Assistant => "assistant",
                _ => "user",
            };
            let content: Vec<Value> = msg
                .content
                .iter()
                .filter_map(content_block_to_anthropic)
                .collect();
            serde_json::json!({"role": role, "content": content})
        })
        .collect();
    body.insert("messages".into(), Value::Array(messages));

    // max_tokens (required by Anthropic API).
    // Default 4096 here differs from the credit check's DEFAULT_MAX_TOKENS (1024).
    // Anthropic requires max_tokens, so we default higher to avoid truncating
    // responses. The billing pre-check uses a conservative 1024 estimate.
    let max_tokens = req.max_tokens.unwrap_or(4096);
    body.insert("max_tokens".into(), Value::from(max_tokens));

    // Thinking config
    if let Some(ref thinking) = req.thinking {
        if thinking.enabled {
            let mut tc = serde_json::json!({"type": "enabled"});
            if let Some(budget) = thinking.budget_tokens {
                tc["budget_tokens"] = Value::from(budget);
            }
            body.insert("thinking".into(), tc);
        }
    }

    // Tools → Anthropic format (input_schema, not parameters)
    if let Some(ref tools) = req.tools {
        let anthropic_tools: Vec<Value> = tools
            .iter()
            .filter_map(|t| match t {
                ToolDefinition::Function {
                    name,
                    description,
                    parameters,
                    cache_control,
                    ..
                } => {
                    let mut tool = serde_json::json!({
                        "name": name,
                        "description": description,
                        "input_schema": parameters,
                    });
                    if let Some(cc) = cache_control {
                        tool["cache_control"] = serde_json::to_value(cc).unwrap_or_default();
                    }
                    Some(tool)
                }
                _ => None,
            })
            .collect();
        if !anthropic_tools.is_empty() {
            body.insert("tools".into(), Value::Array(anthropic_tools));
        }
    }

    // Tool choice → Anthropic format
    if let Some(ref tc) = req.tool_choice {
        let choice = match tc {
            ToolChoice::Mode(mode) => match mode.as_str() {
                "auto" => serde_json::json!({"type": "auto"}),
                "none" => serde_json::json!({"type": "none"}),
                "required" => serde_json::json!({"type": "any"}),
                _ => serde_json::json!({"type": mode}),
            },
            ToolChoice::Named { name, .. } => {
                serde_json::json!({"type": "tool", "name": name})
            }
        };
        body.insert("tool_choice".into(), choice);
    }

    // Generation parameters
    if let Some(t) = req.temperature {
        body.insert("temperature".into(), serde_json::json!(t));
    }
    if let Some(t) = req.top_p {
        body.insert("top_p".into(), serde_json::json!(t));
    }
    if let Some(ref stop) = req.stop {
        body.insert("stop_sequences".into(), serde_json::json!(stop));
    }
    if req.stream {
        body.insert("stream".into(), Value::Bool(true));
    }

    // Note: Anthropic has no native response_format or seed support.
    // These are omitted (Graceful policy); users needing JSON output
    // from Anthropic should use system prompt instructions.
    if req.response_format.is_some() {
        debug_!("anthropic: response_format not supported, omitting from request");
    }
    if req.seed.is_some() {
        debug_!("anthropic: seed not supported, omitting from request");
    }

    // Merge provider_params
    let mut body_value = Value::Object(body);
    merge_provider_params(&mut body_value, &req.provider_params);

    serde_json::to_vec(&body_value)
}

/// Convert a ContentBlock to Anthropic Messages API JSON.
/// Returns None for blocks not representable in Anthropic format.
fn content_block_to_anthropic(block: &ContentBlock) -> Option<Value> {
    match block {
        ContentBlock::Text {
            text,
            cache_control,
            ..
        } => {
            let mut v = serde_json::json!({"type": "text", "text": text});
            if let Some(cc) = cache_control {
                v["cache_control"] = serde_json::to_value(cc).unwrap_or_default();
            }
            Some(v)
        }
        ContentBlock::Thinking {
            thinking,
            signature,
            ..
        } => {
            let mut v = serde_json::json!({"type": "thinking", "thinking": thinking});
            if let Some(sig) = signature {
                v["signature"] = Value::String(sig.clone());
            }
            Some(v)
        }
        ContentBlock::ToolUse { id, name, input } => Some(serde_json::json!({
            "type": "tool_use",
            "id": id,
            "name": name,
            "input": input,
        })),
        ContentBlock::ToolResult {
            tool_use_id,
            content,
            is_error,
        } => {
            let result_content: Vec<Value> = content
                .iter()
                .map(|c| match c {
                    ToolResultContent::Text { text } => {
                        serde_json::json!({"type": "text", "text": text})
                    }
                    ToolResultContent::Image {
                        source: ImageSource::Base64 { data, media_type },
                    } => serde_json::json!({
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "data": data,
                            "media_type": media_type.as_deref().unwrap_or("image/png"),
                        }
                    }),
                    ToolResultContent::Image {
                        source: ImageSource::Url { url },
                    } => serde_json::json!({
                        "type": "image",
                        "source": {"type": "url", "url": url}
                    }),
                })
                .collect();
            let mut v = serde_json::json!({
                "type": "tool_result",
                "tool_use_id": tool_use_id,
                "content": result_content,
            });
            if let Some(true) = is_error {
                v["is_error"] = Value::Bool(true);
            }
            Some(v)
        }
        ContentBlock::Image {
            source: ImageSource::Base64 { data, media_type },
        } => Some(serde_json::json!({
            "type": "image",
            "source": {
                "type": "base64",
                "data": data,
                "media_type": media_type.as_deref().unwrap_or("image/png"),
            }
        })),
        ContentBlock::Image {
            source: ImageSource::Url { url },
        } => Some(serde_json::json!({
            "type": "image",
            "source": {"type": "url", "url": url}
        })),
        ContentBlock::Document {
            source,
            title,
            media_type,
        } => {
            let src = match source {
                DocumentSource::Base64 {
                    data,
                    media_type: src_mt,
                } => serde_json::json!({
                    "type": "base64",
                    "data": data,
                    "media_type": src_mt.as_deref()
                        .or(media_type.as_deref())
                        .unwrap_or("application/pdf"),
                }),
                DocumentSource::Url { url } => serde_json::json!({
                    "type": "url",
                    "url": url,
                }),
            };
            let mut v = serde_json::json!({
                "type": "document",
                "source": src,
            });
            if let Some(t) = title {
                v["title"] = Value::String(t.clone());
            }
            Some(v)
        }
        // Audio and other blocks not natively supported by Anthropic; skip.
        // Note: this is a request-path function — ConversionPolicy/record_drop
        // is not applied here (only governs response-path conversions).
        _ => None,
    }
}

/// Parse an Anthropic Messages API response body into UniversalResponse.
///
/// Used when upstream provider returns Anthropic format.
pub fn parse_anthropic_response(body: &[u8]) -> Result<UniversalResponse, serde_json::Error> {
    let raw: AnthropicResponseRaw = serde_json::from_slice(body)?;
    Ok(raw.into_unified())
}

// ── Raw types for parsing Anthropic response ──

#[derive(Deserialize)]
struct AnthropicResponseRaw {
    id: String,
    model: String,
    content: Vec<AnthropicContentBlockRaw>,
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    usage: Option<AnthropicUsageRaw>,
}

#[derive(Deserialize)]
struct AnthropicUsageRaw {
    #[serde(default)]
    input_tokens: u32,
    #[serde(default)]
    output_tokens: u32,
    #[serde(default)]
    cache_creation_input_tokens: Option<u32>,
    #[serde(default)]
    cache_read_input_tokens: Option<u32>,
    /// Forward-compatible: Anthropic may add thinking token counts.
    #[serde(default)]
    thinking_tokens: Option<u32>,
}

impl AnthropicResponseRaw {
    fn into_unified(self) -> UniversalResponse {
        let content: Vec<ContentBlock> = self
            .content
            .into_iter()
            .filter_map(anthropic_block_to_content_block)
            .collect();

        let stop_reason = self.stop_reason.as_deref().map(|s| match s {
            "end_turn" | "stop_sequence" => StopReason::Stop,
            "max_tokens" => StopReason::MaxTokens,
            "tool_use" => StopReason::ToolUse,
            "content_filter" => StopReason::ContentFilter,
            "error" => StopReason::Error,
            _ => StopReason::Stop,
        });

        let usage = self
            .usage
            .map(|u| Usage {
                input_tokens: u.input_tokens,
                output_tokens: u.output_tokens,
                thinking_tokens: u.thinking_tokens,
                cache_creation_tokens: u.cache_creation_input_tokens,
                cache_read_tokens: u.cache_read_input_tokens,
                search_queries: None,
            })
            .unwrap_or_default();

        UniversalResponse {
            id: self.id,
            model: self.model,
            content,
            stop_reason,
            usage,
            status: Some(ResponseStatus::Completed),
            provider_metadata: None,
            ..Default::default()
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Gemini API: request serialization + response parsing
// (gateway → upstream provider using Gemini API format)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Serialize UniversalRequest to Gemini API request body.
///
/// Endpoint: POST {base_url}/v1beta/models/{model}:generateContent
/// Auth: x-goog-api-key header (handled by caller).
pub fn to_gemini_request_body(req: &UniversalRequest) -> Result<Vec<u8>, serde_json::Error> {
    // Build tool_use_id → name map so ToolResult can produce functionResponse with correct name
    let tool_name_map: std::collections::HashMap<&str, &str> = req
        .messages
        .iter()
        .flat_map(|msg| msg.content.iter())
        .filter_map(|block| match block {
            ContentBlock::ToolUse { id, name, .. } => Some((id.as_str(), name.as_str())),
            _ => None,
        })
        .collect();

    let mut body = serde_json::json!({
        "contents": build_gemini_contents(&req.messages, &tool_name_map),
    });

    // req.system → systemInstruction
    if let Some(ref sys) = req.system {
        let parts = build_gemini_system_parts(sys);
        if !parts.is_empty() {
            body["systemInstruction"] = serde_json::json!({"parts": parts});
        }
    }

    // System-role messages in messages array → also fold into systemInstruction
    let sys_from_msgs: Vec<Value> = req
        .messages
        .iter()
        .filter(|m| m.role == Role::System)
        .flat_map(|m| m.content.iter())
        .filter_map(|b| match b {
            ContentBlock::Text { text, .. } => Some(serde_json::json!({"text": text})),
            _ => None,
        })
        .collect();
    if !sys_from_msgs.is_empty() {
        if let Some(si) = body.get_mut("systemInstruction") {
            if let Some(arr) = si.get_mut("parts").and_then(|p| p.as_array_mut()) {
                arr.extend(sys_from_msgs);
            }
        } else {
            body["systemInstruction"] = serde_json::json!({"parts": sys_from_msgs});
        }
    }

    // tools → tools[].functionDeclarations[]
    if let Some(ref tools) = req.tools {
        let decls: Vec<Value> = tools
            .iter()
            .filter_map(tool_to_gemini_declaration)
            .collect();
        if !decls.is_empty() {
            body["tools"] = serde_json::json!([{"functionDeclarations": decls}]);
        }
    }

    // generationConfig
    let mut gen_config = serde_json::Map::new();
    if let Some(max) = req.max_tokens {
        gen_config.insert("maxOutputTokens".into(), Value::from(max));
    }
    if let Some(t) = req.temperature {
        gen_config.insert("temperature".into(), serde_json::json!(t));
    }
    if let Some(t) = req.top_p {
        gen_config.insert("topP".into(), serde_json::json!(t));
    }
    if let Some(ref stop) = req.stop {
        gen_config.insert("stopSequences".into(), serde_json::json!(stop));
    }
    if let Some(seed) = req.seed {
        gen_config.insert("seed".into(), Value::from(seed));
    }
    // response_format → responseMimeType
    if let Some(ref rf) = req.response_format {
        match rf {
            ResponseFormatSpec::JsonObject | ResponseFormatSpec::JsonSchema { .. } => {
                gen_config.insert(
                    "responseMimeType".into(),
                    Value::String("application/json".into()),
                );
                if let ResponseFormatSpec::JsonSchema { schema, .. } = rf {
                    gen_config.insert("responseSchema".into(), schema.clone());
                }
            }
            ResponseFormatSpec::Text => {}
        }
    }
    if !gen_config.is_empty() {
        body["generationConfig"] = Value::Object(gen_config);
    }

    // Merge provider_params into body.
    merge_provider_params(&mut body, &req.provider_params);

    serde_json::to_vec(&body)
}

/// Build Gemini `contents` array from messages (skips system-role messages).
fn build_gemini_contents(
    messages: &[UniversalMessage],
    tool_name_map: &std::collections::HashMap<&str, &str>,
) -> Vec<Value> {
    let mut contents = Vec::new();

    for msg in messages {
        if msg.role == Role::System {
            continue;
        }

        let role = match msg.role {
            Role::User | Role::Tool => "user",
            Role::Assistant => "model",
            Role::System => continue,
        };

        let parts: Vec<Value> = msg
            .content
            .iter()
            .filter_map(|block| content_block_to_gemini_part(block, tool_name_map))
            .collect();

        if !parts.is_empty() {
            contents.push(serde_json::json!({
                "role": role,
                "parts": parts,
            }));
        }
    }

    contents
}

/// Build systemInstruction parts from system ContentBlocks.
fn build_gemini_system_parts(system: &[ContentBlock]) -> Vec<Value> {
    system
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text { text, .. } => Some(serde_json::json!({"text": text})),
            _ => None,
        })
        .collect()
}

/// Convert a ContentBlock to a Gemini Part JSON value.
fn content_block_to_gemini_part(
    block: &ContentBlock,
    tool_name_map: &std::collections::HashMap<&str, &str>,
) -> Option<Value> {
    match block {
        ContentBlock::Text { text, .. } => Some(serde_json::json!({"text": text})),
        ContentBlock::ToolUse { name, input, .. } => Some(serde_json::json!({
            "functionCall": {"name": name, "args": input}
        })),
        ContentBlock::ToolResult {
            tool_use_id,
            content,
            ..
        } => {
            // Gemini correlates by function name, not ID
            let name = tool_name_map
                .get(tool_use_id.as_str())
                .copied()
                .unwrap_or(tool_use_id.as_str());
            let output_text = content
                .iter()
                .filter_map(|c| match c {
                    ToolResultContent::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("");
            Some(serde_json::json!({
                "functionResponse": {
                    "name": name,
                    "response": {"result": output_text},
                }
            }))
        }
        ContentBlock::Image {
            source: ImageSource::Base64 { data, media_type },
        } => Some(serde_json::json!({
            "inlineData": {
                "mimeType": media_type.as_deref().unwrap_or("image/png"),
                "data": data,
            }
        })),
        ContentBlock::Image { .. } => {
            debug_!("gemini: dropping URL-based image (only base64 inlineData supported)");
            None
        }
        ContentBlock::Audio {
            source: AudioSource::Base64 { data, media_type },
            format,
        } => {
            let mime = media_type
                .as_deref()
                .or(format.as_deref().map(|f| match f {
                    "mp3" => "audio/mp3",
                    "wav" => "audio/wav",
                    "ogg" => "audio/ogg",
                    "flac" => "audio/flac",
                    _ => "audio/mp3",
                }))
                .unwrap_or("audio/mp3");
            Some(serde_json::json!({
                "inlineData": { "mimeType": mime, "data": data }
            }))
        }
        ContentBlock::Audio { .. } => None,
        ContentBlock::Document {
            source: DocumentSource::Base64 { data, media_type },
            title: _,
            media_type: doc_media_type,
        } => {
            let mime = media_type
                .as_deref()
                .or(doc_media_type.as_deref())
                .unwrap_or("application/pdf");
            Some(serde_json::json!({
                "inlineData": { "mimeType": mime, "data": data }
            }))
        }
        ContentBlock::Document { .. } => None,
        ContentBlock::Thinking { thinking, .. } => {
            if !thinking.is_empty() {
                Some(serde_json::json!({"text": thinking, "thought": true}))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Convert ToolDefinition → Gemini functionDeclaration JSON.
/// Only Function tools are supported; other tool types are skipped.
fn tool_to_gemini_declaration(tool: &ToolDefinition) -> Option<Value> {
    match tool {
        ToolDefinition::Function {
            name,
            description,
            parameters,
            ..
        } => Some(serde_json::json!({
            "name": name,
            "description": description,
            "parameters": parameters,
        })),
        _ => None,
    }
}

/// Parse Gemini API response body → UniversalResponse.
///
/// Note: `model` field is set from Gemini's `modelVersion` if present;
/// the caller (Gemini adapter) should override with the request model if empty.
pub fn parse_gemini_response(body: &[u8]) -> Result<UniversalResponse, serde_json::Error> {
    let raw: GeminiResponseRaw = serde_json::from_slice(body)?;
    Ok(raw.into_unified())
}

// ── Raw types for parsing Gemini response ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiResponseRaw {
    #[serde(default)]
    candidates: Option<Vec<GeminiCandidate>>,
    #[serde(default)]
    usage_metadata: Option<GeminiUsageMetadata>,
    #[serde(default)]
    model_version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiCandidate {
    #[serde(default)]
    content: Option<GeminiContentRaw>,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct GeminiContentRaw {
    #[allow(dead_code)]
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    parts: Option<Vec<GeminiPartRaw>>,
}

/// Flat struct — multiple optional fields determine the Part type.
/// E.g. `{"text": "...", "thought": true}` → Thinking block.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiPartRaw {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    thought: Option<bool>,
    #[serde(default)]
    function_call: Option<GeminiFunctionCallRaw>,
}

#[derive(Deserialize)]
struct GeminiFunctionCallRaw {
    name: String,
    #[serde(default)]
    args: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiUsageMetadata {
    #[serde(default)]
    prompt_token_count: Option<u32>,
    #[serde(default)]
    candidates_token_count: Option<u32>,
    #[serde(default)]
    thoughts_token_count: Option<u32>,
}

/// Map Gemini finishReason string to StopReason.
fn gemini_finish_reason(reason: &str) -> StopReason {
    match reason {
        "STOP" => StopReason::Stop,
        "MAX_TOKENS" => StopReason::MaxTokens,
        "FUNCTION_CALL" => StopReason::ToolUse,
        "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" => {
            StopReason::ContentFilter
        }
        _ => StopReason::Stop,
    }
}

/// Generate a unique synthetic call ID (Gemini responses lack function call IDs).
/// Generate a unique call ID for Gemini tool calls (which lack native IDs).
///
/// The counter wraps at `u32::MAX` (~4.3B) but the 48-bit timestamp prefix
/// keeps IDs practically unique across wraps.
fn gemini_call_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("call_{:x}_{}", ts & 0xFFFFFFFFFFFF, n)
}

/// Convert a Gemini Part to a ContentBlock.
fn gemini_part_to_content_block(part: &GeminiPartRaw) -> Option<ContentBlock> {
    // Function call takes priority
    if let Some(fc) = &part.function_call {
        return Some(ContentBlock::ToolUse {
            id: gemini_call_id(),
            name: fc.name.clone(),
            input: fc.args.clone().unwrap_or(Value::Object(Default::default())),
        });
    }

    // Thought text (Gemini thinking/reasoning)
    if part.thought.unwrap_or(false) {
        if let Some(text) = &part.text {
            return Some(ContentBlock::Thinking {
                thinking: text.clone(),
                signature: None,
                summary: None,
                redacted: false,
            });
        }
    }

    // Regular text
    if let Some(text) = &part.text {
        return Some(ContentBlock::Text {
            text: text.clone(),
            cache_control: None,
            annotations: None,
        });
    }

    None
}

impl GeminiResponseRaw {
    fn into_unified(self) -> UniversalResponse {
        let candidate = self.candidates.and_then(|mut c| {
            if c.is_empty() {
                None
            } else {
                Some(c.swap_remove(0))
            }
        });

        let (content, stop_reason) = match candidate {
            Some(c) => {
                let blocks: Vec<ContentBlock> = c
                    .content
                    .and_then(|content| content.parts)
                    .map(|parts| {
                        parts
                            .iter()
                            .filter_map(gemini_part_to_content_block)
                            .collect()
                    })
                    .unwrap_or_default();

                let stop = c.finish_reason.as_deref().map(gemini_finish_reason);
                (blocks, stop)
            }
            None => (vec![], None),
        };

        let usage = self
            .usage_metadata
            .map(|u| Usage {
                input_tokens: u.prompt_token_count.unwrap_or(0),
                output_tokens: u.candidates_token_count.unwrap_or(0),
                thinking_tokens: u.thoughts_token_count,
                ..Default::default()
            })
            .unwrap_or_default();

        let provider_metadata = self.model_version.as_deref().map(|v| {
            serde_json::json!({
                "provider": "gemini",
                "data": { "model_version": v },
            })
        });

        UniversalResponse {
            id: format!("gemini_{}", gemini_call_id()),
            model: self.model_version.unwrap_or_default(),
            content,
            stop_reason,
            usage,
            status: Some(ResponseStatus::Completed),
            provider_metadata,
            ..Default::default()
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Tests
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_openai_request() {
        let json = br#"{
            "model": "gpt-4",
            "messages": [
                {"role": "user", "content": "Hello"}
            ],
            "stream": false,
            "max_tokens": 1024
        }"#;
        let req = parse_openai_request(json).unwrap();
        assert_eq!(req.model, "gpt-4");
        assert_eq!(req.messages[0].text_content(), "Hello");
        assert_eq!(req.max_tokens, Some(1024));
    }

    #[test]
    fn test_to_openai_response() {
        let resp = UniversalResponse {
            id: "chatcmpl-123".into(),
            model: "gpt-4".into(),
            content: vec![ContentBlock::Text {
                text: "Hello!".into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["id"], "chatcmpl-123");
        assert_eq!(json["object"], "chat.completion");
        assert_eq!(json["choices"][0]["message"]["content"], "Hello!");
        assert_eq!(json["choices"][0]["finish_reason"], "stop");
        assert_eq!(json["usage"]["prompt_tokens"], 10);
        assert_eq!(json["usage"]["completion_tokens"], 5);
        assert_eq!(json["usage"]["total_tokens"], 15);
    }

    #[test]
    fn test_to_openai_response_with_tool_calls() {
        let resp = UniversalResponse {
            id: "chatcmpl-456".into(),
            model: "gpt-4".into(),
            content: vec![ContentBlock::ToolUse {
                id: "call_1".into(),
                name: "get_weather".into(),
                input: serde_json::json!({"city": "Beijing"}),
            }],
            stop_reason: Some(StopReason::ToolUse),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["choices"][0]["finish_reason"], "tool_calls");
        assert!(json["choices"][0]["message"]["content"].is_null());
        assert_eq!(
            json["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
            "get_weather"
        );
    }

    #[test]
    fn test_parse_openai_response() {
        let body = br#"{
            "id": "chatcmpl-789",
            "object": "chat.completion",
            "created": 1700000000,
            "model": "gpt-4",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": "Hi there"},
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 5, "completion_tokens": 3, "total_tokens": 8}
        }"#;

        let resp = parse_openai_response(body).unwrap();
        assert_eq!(resp.id, "chatcmpl-789");
        assert_eq!(resp.model, "gpt-4");
        assert_eq!(resp.stop_reason, Some(StopReason::Stop));
        assert_eq!(resp.usage.input_tokens, 5);
        assert_eq!(resp.usage.output_tokens, 3);

        // Content should have one text block
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::Text { text, .. } = &resp.content[0] {
            assert_eq!(text, "Hi there");
        } else {
            panic!("expected Text block");
        }
    }

    #[test]
    fn test_roundtrip_request_body() {
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            stream: false,
            ..Default::default()
        };
        let body = to_openai_request_body(&req).unwrap();
        let parsed = parse_openai_request(&body).unwrap();
        assert_eq!(parsed.model, "gpt-4");
        assert_eq!(parsed.messages[0].text_content(), "Hello");
    }

    // ── Responses API tests ──

    #[test]
    fn test_parse_responses_string_input() {
        let json = br#"{"model": "gpt-4o", "input": "Hello"}"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.model, "gpt-4o");
        assert_eq!(req.messages.len(), 1);
        assert_eq!(req.messages[0].role, Role::User);
        assert_eq!(req.messages[0].text_content(), "Hello");
        assert!(!req.stream);
    }

    #[test]
    fn test_parse_responses_items_array() {
        let json = br#"{
            "model": "gpt-4o",
            "input": [
                {"type": "message", "role": "user", "content": "What is 2+2?"},
                {"type": "message", "role": "assistant", "content": "4"},
                {"type": "message", "role": "user", "content": "And 3+3?"}
            ]
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.messages.len(), 3);
        assert_eq!(req.messages[0].role, Role::User);
        assert_eq!(req.messages[0].text_content(), "What is 2+2?");
        assert_eq!(req.messages[1].role, Role::Assistant);
        assert_eq!(req.messages[1].text_content(), "4");
        assert_eq!(req.messages[2].role, Role::User);
        assert_eq!(req.messages[2].text_content(), "And 3+3?");
    }

    #[test]
    fn test_parse_responses_instructions() {
        let json = br#"{
            "model": "gpt-4o",
            "input": "Hello",
            "instructions": "You are a helpful assistant"
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert!(req.system.is_some());
        let system = req.system.unwrap();
        assert_eq!(system.len(), 1);
        if let ContentBlock::Text { text, .. } = &system[0] {
            assert_eq!(text, "You are a helpful assistant");
        } else {
            panic!("expected Text block in system");
        }
    }

    #[test]
    fn test_parse_responses_function_call_output() {
        let json = br#"{
            "model": "gpt-4o",
            "input": [
                {"type": "function_call", "id": "fc_1", "name": "get_weather", "arguments": "{\"city\":\"Tokyo\"}"},
                {"type": "function_call_output", "call_id": "fc_1", "output": "Sunny, 25C"}
            ]
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.messages.len(), 2);

        // First: assistant ToolUse
        assert_eq!(req.messages[0].role, Role::Assistant);
        if let ContentBlock::ToolUse { id, name, .. } = &req.messages[0].content[0] {
            assert_eq!(id, "fc_1");
            assert_eq!(name, "get_weather");
        } else {
            panic!("expected ToolUse block");
        }

        // Second: user ToolResult
        assert_eq!(req.messages[1].role, Role::User);
        if let ContentBlock::ToolResult {
            tool_use_id,
            content,
            ..
        } = &req.messages[1].content[0]
        {
            assert_eq!(tool_use_id, "fc_1");
            if let ToolResultContent::Text { text } = &content[0] {
                assert_eq!(text, "Sunny, 25C");
            } else {
                panic!("expected Text in ToolResult");
            }
        } else {
            panic!("expected ToolResult block");
        }
    }

    #[test]
    fn test_parse_responses_tools() {
        let json = br#"{
            "model": "gpt-4o",
            "input": "Search for rust",
            "tools": [
                {"type": "function", "name": "search", "description": "Search the web", "parameters": {"type": "object"}},
                {"type": "web_search_preview"},
                {"type": "code_interpreter"}
            ]
        }"#;
        let req = parse_responses_request(json).unwrap();
        let tools = req.tools.unwrap();
        assert_eq!(tools.len(), 3);
        assert!(matches!(tools[0], ToolDefinition::Function { .. }));
        assert!(matches!(tools[1], ToolDefinition::WebSearch { .. }));
        assert!(matches!(tools[2], ToolDefinition::CodeInterpreter { .. }));
    }

    #[test]
    fn test_parse_responses_state_fields() {
        let json = br#"{
            "model": "gpt-4o",
            "input": "Continue",
            "previous_response_id": "resp_abc123",
            "store": true,
            "max_output_tokens": 2048,
            "temperature": 0.7,
            "stream": true
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.previous_response_id.as_deref(), Some("resp_abc123"));
        assert_eq!(req.store, Some(true));
        assert_eq!(req.max_tokens, Some(2048));
        assert_eq!(req.temperature, Some(0.7));
        assert!(req.stream);
    }

    #[test]
    fn test_to_responses_text() {
        let resp = UniversalResponse {
            id: "resp_001".into(),
            model: "gpt-4o".into(),
            content: vec![ContentBlock::Text {
                text: "Hello!".into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_responses_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["id"], "resp_001");
        assert_eq!(json["object"], "response");
        assert_eq!(json["status"], "completed");
        assert_eq!(json["output"][0]["type"], "message");
        assert_eq!(json["output"][0]["role"], "assistant");
        assert_eq!(json["output"][0]["content"][0]["type"], "output_text");
        assert_eq!(json["output"][0]["content"][0]["text"], "Hello!");
        assert_eq!(json["usage"]["input_tokens"], 10);
        assert_eq!(json["usage"]["output_tokens"], 5);
        assert_eq!(json["usage"]["total_tokens"], 15);
    }

    #[test]
    fn test_to_responses_thinking() {
        let resp = UniversalResponse {
            id: "resp_002".into(),
            model: "o3".into(),
            content: vec![
                ContentBlock::Thinking {
                    thinking: "Let me reason about this...".into(),
                    signature: None,
                    summary: Some("Reasoning about the problem".into()),
                    redacted: false,
                },
                ContentBlock::Text {
                    text: "The answer is 42".into(),
                    cache_control: None,
                    annotations: None,
                },
            ],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_responses_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["output"][0]["type"], "reasoning");
        assert_eq!(json["output"][0]["summary"][0]["type"], "summary_text");
        assert_eq!(
            json["output"][0]["summary"][0]["text"],
            "Reasoning about the problem"
        );
        assert_eq!(json["output"][1]["type"], "message");
        assert_eq!(json["output"][1]["content"][0]["text"], "The answer is 42");
    }

    #[test]
    fn test_to_responses_tool_use() {
        let resp = UniversalResponse {
            id: "resp_003".into(),
            model: "gpt-4o".into(),
            content: vec![ContentBlock::ToolUse {
                id: "fc_1".into(),
                name: "get_weather".into(),
                input: serde_json::json!({"city": "Beijing"}),
            }],
            stop_reason: Some(StopReason::ToolUse),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_responses_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["status"], "completed");
        assert_eq!(json["output"][0]["type"], "function_call");
        assert_eq!(json["output"][0]["call_id"], "fc_1");
        assert_eq!(json["output"][0]["name"], "get_weather");
    }

    #[test]
    fn test_to_responses_status_mapping() {
        let make_resp = |stop: StopReason| UniversalResponse {
            id: "r".into(),
            model: "m".into(),
            content: vec![],
            stop_reason: Some(stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        assert_eq!(
            to_responses_response(&make_resp(StopReason::Stop), ConversionPolicy::Graceful)
                .unwrap()
                .0["status"],
            "completed"
        );
        assert_eq!(
            to_responses_response(&make_resp(StopReason::ToolUse), ConversionPolicy::Graceful)
                .unwrap()
                .0["status"],
            "completed"
        );
        assert_eq!(
            to_responses_response(
                &make_resp(StopReason::MaxTokens),
                ConversionPolicy::Graceful
            )
            .unwrap()
            .0["status"],
            "incomplete"
        );
        assert_eq!(
            to_responses_response(
                &make_resp(StopReason::ContentFilter),
                ConversionPolicy::Graceful
            )
            .unwrap()
            .0["status"],
            "failed"
        );
    }

    // ── Outbound Responses API tests ──

    #[test]
    fn test_to_responses_request_body() {
        let req = UniversalRequest {
            model: "gpt-4o".into(),
            messages: vec![
                UniversalMessage::text(Role::User, "Hello"),
                UniversalMessage::text(Role::Assistant, "Hi there"),
                UniversalMessage::text(Role::User, "How are you?"),
            ],
            system: Some(vec![ContentBlock::Text {
                text: "You are helpful".into(),
                cache_control: None,
                annotations: None,
            }]),
            max_tokens: Some(2048),
            temperature: Some(0.7),
            ..Default::default()
        };

        let body = to_responses_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(json["model"], "gpt-4o");
        assert_eq!(json["instructions"], "You are helpful");
        assert_eq!(json["max_output_tokens"], 2048);
        assert_eq!(json["input"].as_array().unwrap().len(), 3);
        assert_eq!(json["input"][0]["type"], "message");
        assert_eq!(json["input"][0]["role"], "user");
        assert_eq!(json["input"][0]["content"], "Hello");
        assert_eq!(json["input"][1]["role"], "assistant");
        assert_eq!(json["input"][2]["content"], "How are you?");
    }

    #[test]
    fn test_to_responses_request_body_with_tools() {
        let req = UniversalRequest {
            model: "gpt-4o".into(),
            messages: vec![UniversalMessage::text(Role::User, "Search rust")],
            tools: Some(vec![
                ToolDefinition::Function {
                    name: "search".into(),
                    description: "Search the web".into(),
                    parameters: serde_json::json!({"type": "object"}),
                    strict: None,
                    cache_control: None,
                },
                ToolDefinition::WebSearch {
                    search_context_size: Some("medium".into()),
                },
            ]),
            ..Default::default()
        };

        let body = to_responses_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        let tools = json["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["type"], "function");
        assert_eq!(tools[0]["name"], "search");
        assert_eq!(tools[1]["type"], "web_search_preview");
        assert_eq!(tools[1]["search_context_size"], "medium");
    }

    #[test]
    fn test_parse_responses_response_text() {
        let body = br#"{
            "id": "resp_001",
            "object": "response",
            "model": "gpt-4o",
            "output": [
                {
                    "type": "message",
                    "role": "assistant",
                    "content": [{"type": "output_text", "text": "Hello world"}]
                }
            ],
            "status": "completed",
            "usage": {"input_tokens": 10, "output_tokens": 5, "total_tokens": 15}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.id, "resp_001");
        assert_eq!(resp.model, "gpt-4o");
        assert_eq!(resp.stop_reason, Some(StopReason::Stop));
        assert_eq!(resp.usage.input_tokens, 10);
        assert_eq!(resp.usage.output_tokens, 5);
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::Text { text, .. } = &resp.content[0] {
            assert_eq!(text, "Hello world");
        } else {
            panic!("expected Text block");
        }
    }

    #[test]
    fn test_parse_responses_response_incomplete() {
        let body = br#"{
            "id": "resp_002",
            "model": "gpt-4o",
            "output": [{"type": "message", "content": [{"type": "output_text", "text": "Partial"}]}],
            "status": "incomplete",
            "usage": {"input_tokens": 5, "output_tokens": 100}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.stop_reason, Some(StopReason::MaxTokens));
    }

    #[test]
    fn test_parse_responses_response_function_call() {
        let body = br#"{
            "id": "resp_003",
            "model": "gpt-4o",
            "output": [
                {
                    "type": "function_call",
                    "id": "fc_1",
                    "call_id": "fc_1",
                    "name": "get_weather",
                    "arguments": "{\"city\":\"Tokyo\"}"
                }
            ],
            "status": "completed",
            "usage": {"input_tokens": 10, "output_tokens": 20}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::ToolUse { id, name, input } = &resp.content[0] {
            assert_eq!(id, "fc_1");
            assert_eq!(name, "get_weather");
            assert_eq!(input["city"], "Tokyo");
        } else {
            panic!("expected ToolUse block");
        }
    }

    #[test]
    fn test_responses_request_roundtrip() {
        // Build a request, serialize to Responses API, parse it back
        let original = UniversalRequest {
            model: "gpt-4o".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            system: Some(vec![ContentBlock::Text {
                text: "Be helpful".into(),
                cache_control: None,
                annotations: None,
            }]),
            max_tokens: Some(1024),
            ..Default::default()
        };

        let body = to_responses_request_body(&original).unwrap();
        let parsed = parse_responses_request(&body).unwrap();

        assert_eq!(parsed.model, "gpt-4o");
        assert_eq!(parsed.messages[0].text_content(), "Hello");
        assert_eq!(parsed.max_tokens, Some(1024));
        assert!(parsed.system.is_some());
    }

    // ── Responses API: extended Item type tests ──

    #[test]
    fn test_parse_responses_response_web_search_call() {
        let body = br#"{
            "id": "resp_ws1",
            "model": "gpt-4o",
            "output": [
                {
                    "type": "web_search_call",
                    "id": "ws_1",
                    "query": "Rust programming language",
                    "status": "completed",
                    "results": [
                        {"title": "Rust Lang", "url": "https://rust-lang.org", "snippet": "A systems language"}
                    ]
                },
                {
                    "type": "message",
                    "content": [{"type": "output_text", "text": "Here are the results"}]
                }
            ],
            "status": "completed",
            "usage": {"input_tokens": 15, "output_tokens": 30}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.content.len(), 2);
        if let ContentBlock::WebSearchCall {
            id,
            query,
            results,
            status,
        } = &resp.content[0]
        {
            assert_eq!(id, "ws_1");
            assert_eq!(query.as_deref(), Some("Rust programming language"));
            assert_eq!(*status, BuiltinToolStatus::Completed);
            let r = results.as_ref().unwrap();
            assert_eq!(r.len(), 1);
            assert_eq!(r[0].title, "Rust Lang");
            assert_eq!(r[0].url, "https://rust-lang.org");
        } else {
            panic!("expected WebSearchCall block");
        }
    }

    #[test]
    fn test_parse_responses_response_file_search_call() {
        let body = br#"{
            "id": "resp_fs1",
            "model": "gpt-4o",
            "output": [
                {
                    "type": "file_search_call",
                    "id": "fs_1",
                    "queries": ["authentication", "login"],
                    "status": "completed",
                    "results": [
                        {"file_id": "file_abc", "filename": "auth.rs", "score": 0.95, "text": "fn login()"}
                    ]
                }
            ],
            "status": "completed",
            "usage": {"input_tokens": 10, "output_tokens": 20}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::FileSearchCall {
            id,
            queries,
            results,
            status,
        } = &resp.content[0]
        {
            assert_eq!(id, "fs_1");
            assert_eq!(
                queries.as_ref().unwrap(),
                &vec!["authentication".to_string(), "login".to_string()]
            );
            assert_eq!(*status, BuiltinToolStatus::Completed);
            let r = results.as_ref().unwrap();
            assert_eq!(r.len(), 1);
            assert_eq!(r[0].file_id, "file_abc");
        } else {
            panic!("expected FileSearchCall block");
        }
    }

    #[test]
    fn test_parse_responses_response_mcp_call() {
        let body = br#"{
            "id": "resp_mcp1",
            "model": "gpt-4o",
            "output": [
                {
                    "type": "mcp_call",
                    "id": "mcp_1",
                    "server_label": "my_server",
                    "tool_name": "read_file",
                    "arguments": "{\"path\":\"/tmp/test.txt\"}",
                    "status": "completed",
                    "result": {"content": "file contents here"}
                }
            ],
            "status": "completed",
            "usage": {"input_tokens": 20, "output_tokens": 15}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::McpCall {
            id,
            server_label,
            tool_name,
            arguments,
            result,
            status,
        } = &resp.content[0]
        {
            assert_eq!(id, "mcp_1");
            assert_eq!(server_label, "my_server");
            assert_eq!(tool_name, "read_file");
            assert_eq!(arguments["path"], "/tmp/test.txt");
            assert_eq!(*status, BuiltinToolStatus::Completed);
            assert!(result.is_some());
        } else {
            panic!("expected McpCall block");
        }
    }

    #[test]
    fn test_parse_responses_response_code_interpreter() {
        let body = br#"{
            "id": "resp_ci1",
            "model": "gpt-4o",
            "output": [
                {
                    "type": "code_interpreter_call",
                    "id": "ci_1",
                    "code": "print(2+2)",
                    "output": "4",
                    "status": "completed"
                }
            ],
            "status": "completed",
            "usage": {"input_tokens": 10, "output_tokens": 10}
        }"#;

        let resp = parse_responses_response(body).unwrap();
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::CodeExecution {
            id,
            code,
            output,
            status,
        } = &resp.content[0]
        {
            assert_eq!(id, "ci_1");
            assert_eq!(code.as_deref(), Some("print(2+2)"));
            assert_eq!(output.as_deref(), Some("4"));
            assert_eq!(*status, BuiltinToolStatus::Completed);
        } else {
            panic!("expected CodeExecution block");
        }
    }

    #[test]
    fn test_parse_responses_input_reasoning() {
        let json = br#"{
            "model": "o3",
            "input": [
                {"type": "reasoning", "summary": [{"type": "summary_text", "text": "Thinking about math"}]},
                {"type": "message", "role": "assistant", "content": "The answer is 4"},
                {"type": "message", "role": "user", "content": "What about 3+3?"}
            ]
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.messages.len(), 3);
        // First: reasoning → assistant Thinking block
        assert_eq!(req.messages[0].role, Role::Assistant);
        if let ContentBlock::Thinking { summary, .. } = &req.messages[0].content[0] {
            assert_eq!(summary.as_deref(), Some("Thinking about math"));
        } else {
            panic!("expected Thinking block");
        }
    }

    #[test]
    fn test_parse_responses_input_web_search_call() {
        let json = br#"{
            "model": "gpt-4o",
            "input": [
                {
                    "type": "web_search_call",
                    "id": "ws_1",
                    "query": "Rust language",
                    "status": "completed",
                    "results": [{"title": "Rust", "url": "https://rust-lang.org"}]
                },
                {"type": "message", "role": "assistant", "content": "Found results"}
            ]
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.messages.len(), 2);
        assert_eq!(req.messages[0].role, Role::Assistant);
        if let ContentBlock::WebSearchCall {
            id, query, status, ..
        } = &req.messages[0].content[0]
        {
            assert_eq!(id, "ws_1");
            assert_eq!(query.as_deref(), Some("Rust language"));
            assert_eq!(*status, BuiltinToolStatus::Completed);
        } else {
            panic!("expected WebSearchCall block");
        }
    }

    #[test]
    fn test_parse_responses_input_mcp_call() {
        let json = br#"{
            "model": "gpt-4o",
            "input": [
                {
                    "type": "mcp_call",
                    "id": "mcp_1",
                    "server_label": "tools",
                    "tool_name": "list_files",
                    "arguments": "{\"dir\":\"/tmp\"}",
                    "status": "completed",
                    "result": {"files": ["a.txt", "b.txt"]}
                }
            ]
        }"#;
        let req = parse_responses_request(json).unwrap();
        assert_eq!(req.messages.len(), 1);
        assert_eq!(req.messages[0].role, Role::Assistant);
        if let ContentBlock::McpCall {
            id,
            server_label,
            tool_name,
            arguments,
            result,
            ..
        } = &req.messages[0].content[0]
        {
            assert_eq!(id, "mcp_1");
            assert_eq!(server_label, "tools");
            assert_eq!(tool_name, "list_files");
            assert_eq!(arguments["dir"], "/tmp");
            assert!(result.is_some());
        } else {
            panic!("expected McpCall block");
        }
    }

    #[test]
    fn test_to_responses_mcp_call() {
        let resp = UniversalResponse {
            id: "resp_mcp".into(),
            model: "gpt-4o".into(),
            content: vec![ContentBlock::McpCall {
                id: "mcp_1".into(),
                server_label: "my_server".into(),
                tool_name: "read_file".into(),
                arguments: serde_json::json!({"path": "/tmp/test"}),
                result: Some(serde_json::json!({"content": "hello"})),
                status: BuiltinToolStatus::Completed,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_responses_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["output"][0]["type"], "mcp_call");
        assert_eq!(json["output"][0]["id"], "mcp_1");
        assert_eq!(json["output"][0]["server_label"], "my_server");
        assert_eq!(json["output"][0]["tool_name"], "read_file");
        assert_eq!(json["output"][0]["status"], "completed");
        assert_eq!(json["output"][0]["result"]["content"], "hello");
    }

    #[test]
    fn test_to_responses_code_execution() {
        let resp = UniversalResponse {
            id: "resp_ce".into(),
            model: "gpt-4o".into(),
            content: vec![ContentBlock::CodeExecution {
                id: "ci_1".into(),
                code: Some("print(42)".into()),
                output: Some("42".into()),
                status: BuiltinToolStatus::Completed,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_responses_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["output"][0]["type"], "code_interpreter_call");
        assert_eq!(json["output"][0]["id"], "ci_1");
        assert_eq!(json["output"][0]["code"], "print(42)");
        assert_eq!(json["output"][0]["output"], "42");
        assert_eq!(json["output"][0]["status"], "completed");
    }

    #[test]
    fn test_to_responses_web_search_call() {
        let resp = UniversalResponse {
            id: "resp_ws".into(),
            model: "gpt-4o".into(),
            content: vec![ContentBlock::WebSearchCall {
                id: "ws_1".into(),
                query: Some("Rust".into()),
                results: Some(vec![WebSearchResult {
                    title: "Rust".into(),
                    url: "https://rust-lang.org".into(),
                    snippet: Some("Systems language".into()),
                }]),
                status: BuiltinToolStatus::Completed,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_responses_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["output"][0]["type"], "web_search_call");
        assert_eq!(json["output"][0]["id"], "ws_1");
        assert_eq!(json["output"][0]["query"], "Rust");
        assert_eq!(json["output"][0]["status"], "completed");
        assert_eq!(json["output"][0]["results"][0]["title"], "Rust");
    }

    #[test]
    fn test_builtin_status_roundtrip() {
        // Verify parse_builtin_status and builtin_status_str are inverse
        assert_eq!(
            parse_builtin_status(Some("completed")),
            BuiltinToolStatus::Completed
        );
        assert_eq!(
            parse_builtin_status(Some("failed")),
            BuiltinToolStatus::Failed
        );
        assert_eq!(
            parse_builtin_status(Some("in_progress")),
            BuiltinToolStatus::InProgress
        );
        assert_eq!(parse_builtin_status(None), BuiltinToolStatus::Completed);
        assert_eq!(
            builtin_status_str(&BuiltinToolStatus::Completed),
            "completed"
        );
        assert_eq!(builtin_status_str(&BuiltinToolStatus::Failed), "failed");
        assert_eq!(
            builtin_status_str(&BuiltinToolStatus::InProgress),
            "in_progress"
        );
    }

    // ── Anthropic Messages API tests ──

    #[test]
    fn test_parse_anthropic_request_simple() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 1024,
            "messages": [
                {"role": "user", "content": "Hello Claude"}
            ]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        assert_eq!(req.model, "claude-3-sonnet-20240229");
        assert_eq!(req.max_tokens, Some(1024));
        assert_eq!(req.messages.len(), 1);
        assert_eq!(req.messages[0].role, Role::User);
        assert_eq!(req.messages[0].text_content(), "Hello Claude");
    }

    #[test]
    fn test_parse_anthropic_request_system_string() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 1024,
            "system": "You are a helpful assistant",
            "messages": [{"role": "user", "content": "Hi"}]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        assert!(req.system.is_some());
        let system = req.system.unwrap();
        assert_eq!(system.len(), 1);
        if let ContentBlock::Text { text, .. } = &system[0] {
            assert_eq!(text, "You are a helpful assistant");
        } else {
            panic!("expected Text block in system");
        }
    }

    #[test]
    fn test_parse_anthropic_request_system_blocks() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 1024,
            "system": [
                {"type": "text", "text": "You are helpful"},
                {"type": "text", "text": "Be concise", "cache_control": {"type": "ephemeral"}}
            ],
            "messages": [{"role": "user", "content": "Hi"}]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        let system = req.system.unwrap();
        assert_eq!(system.len(), 2);
        if let ContentBlock::Text {
            text,
            cache_control,
            ..
        } = &system[1]
        {
            assert_eq!(text, "Be concise");
            assert!(cache_control.is_some());
        } else {
            panic!("expected Text block with cache_control");
        }
    }

    #[test]
    fn test_parse_anthropic_request_content_blocks() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 1024,
            "messages": [
                {
                    "role": "user",
                    "content": [
                        {"type": "text", "text": "What is this?"},
                        {"type": "image", "source": {"type": "base64", "data": "iVBOR...", "media_type": "image/png"}}
                    ]
                }
            ]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        assert_eq!(req.messages[0].content.len(), 2);
        assert!(
            matches!(&req.messages[0].content[0], ContentBlock::Text { text, .. } if text == "What is this?")
        );
        assert!(matches!(
            &req.messages[0].content[1],
            ContentBlock::Image { .. }
        ));
    }

    #[test]
    fn test_parse_anthropic_request_tool_use_and_result() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 1024,
            "messages": [
                {"role": "user", "content": "What's the weather?"},
                {
                    "role": "assistant",
                    "content": [
                        {"type": "tool_use", "id": "tu_1", "name": "get_weather", "input": {"city": "Tokyo"}}
                    ]
                },
                {
                    "role": "user",
                    "content": [
                        {"type": "tool_result", "tool_use_id": "tu_1", "content": "Sunny, 25C"}
                    ]
                }
            ]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        assert_eq!(req.messages.len(), 3);

        // Assistant tool_use
        if let ContentBlock::ToolUse { id, name, input } = &req.messages[1].content[0] {
            assert_eq!(id, "tu_1");
            assert_eq!(name, "get_weather");
            assert_eq!(input["city"], "Tokyo");
        } else {
            panic!("expected ToolUse block");
        }

        // User tool_result
        if let ContentBlock::ToolResult {
            tool_use_id,
            content,
            ..
        } = &req.messages[2].content[0]
        {
            assert_eq!(tool_use_id, "tu_1");
            if let ToolResultContent::Text { text } = &content[0] {
                assert_eq!(text, "Sunny, 25C");
            }
        } else {
            panic!("expected ToolResult block");
        }
    }

    #[test]
    fn test_parse_anthropic_request_tools() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 1024,
            "messages": [{"role": "user", "content": "Hi"}],
            "tools": [
                {
                    "name": "get_weather",
                    "description": "Get weather for a city",
                    "input_schema": {"type": "object", "properties": {"city": {"type": "string"}}}
                }
            ]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        let tools = req.tools.unwrap();
        assert_eq!(tools.len(), 1);
        if let ToolDefinition::Function {
            name,
            description,
            parameters,
            ..
        } = &tools[0]
        {
            assert_eq!(name, "get_weather");
            assert_eq!(description, "Get weather for a city");
            assert_eq!(parameters["type"], "object");
        } else {
            panic!("expected Function tool");
        }
    }

    #[test]
    fn test_parse_anthropic_request_thinking() {
        let json = br#"{
            "model": "claude-3-sonnet-20240229",
            "max_tokens": 16384,
            "thinking": {"type": "enabled", "budget_tokens": 10000},
            "messages": [
                {"role": "user", "content": "Complex question"},
                {
                    "role": "assistant",
                    "content": [
                        {"type": "thinking", "thinking": "Let me think...", "signature": "sig123"},
                        {"type": "text", "text": "My answer"}
                    ]
                }
            ]
        }"#;
        let req = parse_anthropic_request(json).unwrap();
        assert!(req.thinking.is_some());
        let thinking = req.thinking.unwrap();
        assert!(thinking.enabled);
        assert_eq!(thinking.budget_tokens, Some(10000));

        // Check thinking block in message
        if let ContentBlock::Thinking {
            thinking,
            signature,
            ..
        } = &req.messages[1].content[0]
        {
            assert_eq!(thinking, "Let me think...");
            assert_eq!(signature.as_deref(), Some("sig123"));
        } else {
            panic!("expected Thinking block");
        }
    }

    #[test]
    fn test_to_anthropic_response_text() {
        let resp = UniversalResponse {
            id: "msg_001".into(),
            model: "claude-3-sonnet-20240229".into(),
            content: vec![ContentBlock::Text {
                text: "Hello!".into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_anthropic_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["id"], "msg_001");
        assert_eq!(json["type"], "message");
        assert_eq!(json["role"], "assistant");
        assert_eq!(json["model"], "claude-3-sonnet-20240229");
        assert_eq!(json["stop_reason"], "end_turn");
        assert_eq!(json["content"][0]["type"], "text");
        assert_eq!(json["content"][0]["text"], "Hello!");
        assert_eq!(json["usage"]["input_tokens"], 10);
        assert_eq!(json["usage"]["output_tokens"], 5);
    }

    #[test]
    fn test_to_anthropic_response_tool_use() {
        let resp = UniversalResponse {
            id: "msg_002".into(),
            model: "claude-3-sonnet-20240229".into(),
            content: vec![ContentBlock::ToolUse {
                id: "tu_1".into(),
                name: "get_weather".into(),
                input: serde_json::json!({"city": "Tokyo"}),
            }],
            stop_reason: Some(StopReason::ToolUse),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_anthropic_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["stop_reason"], "tool_use");
        assert_eq!(json["content"][0]["type"], "tool_use");
        assert_eq!(json["content"][0]["id"], "tu_1");
        assert_eq!(json["content"][0]["name"], "get_weather");
        assert_eq!(json["content"][0]["input"]["city"], "Tokyo");
    }

    #[test]
    fn test_to_anthropic_response_thinking() {
        let resp = UniversalResponse {
            id: "msg_003".into(),
            model: "claude-3-sonnet-20240229".into(),
            content: vec![
                ContentBlock::Thinking {
                    thinking: "Let me think...".into(),
                    signature: Some("sig_abc".into()),
                    summary: None,
                    redacted: false,
                },
                ContentBlock::Text {
                    text: "The answer".into(),
                    cache_control: None,
                    annotations: None,
                },
            ],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_anthropic_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["content"][0]["type"], "thinking");
        assert_eq!(json["content"][0]["thinking"], "Let me think...");
        assert_eq!(json["content"][0]["signature"], "sig_abc");
        assert_eq!(json["content"][1]["type"], "text");
        assert_eq!(json["content"][1]["text"], "The answer");
    }

    #[test]
    fn test_to_anthropic_response_cache_usage() {
        let resp = UniversalResponse {
            id: "msg_004".into(),
            model: "claude-3-sonnet-20240229".into(),
            content: vec![],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 100,
                output_tokens: 50,
                cache_creation_tokens: Some(200),
                cache_read_tokens: Some(80),
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (json, _) = to_anthropic_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(json["usage"]["input_tokens"], 100);
        assert_eq!(json["usage"]["output_tokens"], 50);
        assert_eq!(json["usage"]["cache_creation_input_tokens"], 200);
        assert_eq!(json["usage"]["cache_read_input_tokens"], 80);
    }

    #[test]
    fn test_to_anthropic_response_stop_reason_mapping() {
        let make_resp = |stop: StopReason| UniversalResponse {
            id: "r".into(),
            model: "m".into(),
            content: vec![],
            stop_reason: Some(stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        assert_eq!(
            to_anthropic_response(&make_resp(StopReason::Stop), ConversionPolicy::Graceful)
                .unwrap()
                .0["stop_reason"],
            "end_turn"
        );
        assert_eq!(
            to_anthropic_response(&make_resp(StopReason::ToolUse), ConversionPolicy::Graceful)
                .unwrap()
                .0["stop_reason"],
            "tool_use"
        );
        assert_eq!(
            to_anthropic_response(
                &make_resp(StopReason::MaxTokens),
                ConversionPolicy::Graceful
            )
            .unwrap()
            .0["stop_reason"],
            "max_tokens"
        );
        assert_eq!(
            to_anthropic_response(
                &make_resp(StopReason::ContentFilter),
                ConversionPolicy::Graceful
            )
            .unwrap()
            .0["stop_reason"],
            "content_filter"
        );
        assert_eq!(
            to_anthropic_response(&make_resp(StopReason::Error), ConversionPolicy::Graceful)
                .unwrap()
                .0["stop_reason"],
            "error"
        );
    }

    #[test]
    fn test_parse_anthropic_response() {
        let body = br#"{
            "id": "msg_123",
            "type": "message",
            "role": "assistant",
            "model": "claude-3-sonnet-20240229",
            "content": [
                {"type": "text", "text": "Hello world"},
                {"type": "thinking", "thinking": "Reasoning here", "signature": "sig_1"}
            ],
            "stop_reason": "end_turn",
            "usage": {
                "input_tokens": 20,
                "output_tokens": 10,
                "cache_creation_input_tokens": 50,
                "cache_read_input_tokens": 30
            }
        }"#;

        let resp = parse_anthropic_response(body).unwrap();
        assert_eq!(resp.id, "msg_123");
        assert_eq!(resp.model, "claude-3-sonnet-20240229");
        assert_eq!(resp.stop_reason, Some(StopReason::Stop));
        assert_eq!(resp.usage.input_tokens, 20);
        assert_eq!(resp.usage.output_tokens, 10);
        assert_eq!(resp.usage.cache_creation_tokens, Some(50));
        assert_eq!(resp.usage.cache_read_tokens, Some(30));
        assert_eq!(resp.content.len(), 2);

        if let ContentBlock::Text { text, .. } = &resp.content[0] {
            assert_eq!(text, "Hello world");
        } else {
            panic!("expected Text block");
        }
        if let ContentBlock::Thinking {
            thinking,
            signature,
            ..
        } = &resp.content[1]
        {
            assert_eq!(thinking, "Reasoning here");
            assert_eq!(signature.as_deref(), Some("sig_1"));
        } else {
            panic!("expected Thinking block");
        }
    }

    #[test]
    fn test_parse_anthropic_response_tool_use() {
        let body = br#"{
            "id": "msg_456",
            "model": "claude-3-sonnet-20240229",
            "content": [
                {"type": "tool_use", "id": "tu_1", "name": "search", "input": {"q": "rust"}}
            ],
            "stop_reason": "tool_use",
            "usage": {"input_tokens": 10, "output_tokens": 20}
        }"#;

        let resp = parse_anthropic_response(body).unwrap();
        assert_eq!(resp.stop_reason, Some(StopReason::ToolUse));
        if let ContentBlock::ToolUse { id, name, input } = &resp.content[0] {
            assert_eq!(id, "tu_1");
            assert_eq!(name, "search");
            assert_eq!(input["q"], "rust");
        } else {
            panic!("expected ToolUse block");
        }
    }

    // ── Gemini API tests ──

    #[test]
    fn test_gemini_request_basic() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![
                UniversalMessage::text(Role::User, "Hello"),
                UniversalMessage::text(Role::Assistant, "Hi there"),
                UniversalMessage::text(Role::User, "How are you?"),
            ],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        let contents = json["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 3);
        assert_eq!(contents[0]["role"], "user");
        assert_eq!(contents[0]["parts"][0]["text"], "Hello");
        assert_eq!(contents[1]["role"], "model");
        assert_eq!(contents[1]["parts"][0]["text"], "Hi there");
        assert_eq!(contents[2]["role"], "user");
        assert_eq!(contents[2]["parts"][0]["text"], "How are you?");
    }

    #[test]
    fn test_gemini_request_system() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            system: Some(vec![ContentBlock::Text {
                text: "You are helpful".into(),
                cache_control: None,
                annotations: None,
            }]),
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(
            json["systemInstruction"]["parts"][0]["text"],
            "You are helpful"
        );
        // System should not appear in contents
        let contents = json["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0]["role"], "user");
    }

    #[test]
    fn test_gemini_request_system_from_messages() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![
                UniversalMessage::text(Role::System, "Be concise"),
                UniversalMessage::text(Role::User, "Hello"),
            ],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        // System message extracted to systemInstruction
        assert_eq!(json["systemInstruction"]["parts"][0]["text"], "Be concise");
        // Only user message in contents
        let contents = json["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0]["role"], "user");
    }

    #[test]
    fn test_gemini_request_tools() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![UniversalMessage::text(Role::User, "What's the weather?")],
            tools: Some(vec![ToolDefinition::Function {
                name: "get_weather".into(),
                description: "Get weather for a city".into(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {"city": {"type": "string"}}
                }),
                strict: None,
                cache_control: None,
            }]),
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        let tools = json["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 1);
        let decls = tools[0]["functionDeclarations"].as_array().unwrap();
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0]["name"], "get_weather");
        assert_eq!(decls[0]["description"], "Get weather for a city");
    }

    #[test]
    fn test_gemini_request_generation_config() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            max_tokens: Some(2048),
            temperature: Some(0.7),
            top_p: Some(0.9),
            stop: Some(vec!["END".into()]),
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(json["generationConfig"]["maxOutputTokens"], 2048);
        // f32 precision: 0.7f32 → 0.6999... in JSON, so check approximately
        let temp = json["generationConfig"]["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001, "temp={temp}");
        let top_p = json["generationConfig"]["topP"].as_f64().unwrap();
        assert!((top_p - 0.9).abs() < 0.001, "top_p={top_p}");
        assert_eq!(json["generationConfig"]["stopSequences"][0], "END");
    }

    #[test]
    fn test_gemini_request_with_tool_result() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![
                UniversalMessage::text(Role::User, "What's the weather?"),
                UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::ToolUse {
                        id: "call_1".into(),
                        name: "get_weather".into(),
                        input: serde_json::json!({"city": "Tokyo"}),
                    }],
                ),
                UniversalMessage::with_blocks(
                    Role::User,
                    vec![ContentBlock::ToolResult {
                        tool_use_id: "call_1".into(),
                        content: vec![ToolResultContent::Text {
                            text: "Sunny, 25C".into(),
                        }],
                        is_error: None,
                    }],
                ),
            ],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        let contents = json["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 3);
        // Model's function call
        assert_eq!(contents[1]["role"], "model");
        assert_eq!(
            contents[1]["parts"][0]["functionCall"]["name"],
            "get_weather"
        );
        assert_eq!(
            contents[1]["parts"][0]["functionCall"]["args"]["city"],
            "Tokyo"
        );
        // User's function response (name resolved from tool_use_id → name map)
        assert_eq!(contents[2]["role"], "user");
        assert_eq!(
            contents[2]["parts"][0]["functionResponse"]["name"],
            "get_weather"
        );
        assert_eq!(
            contents[2]["parts"][0]["functionResponse"]["response"]["result"],
            "Sunny, 25C"
        );
    }

    #[test]
    fn test_parse_gemini_response_text() {
        let body = br#"{
            "candidates": [{
                "content": {
                    "parts": [{"text": "Hello world"}],
                    "role": "model"
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 10,
                "candidatesTokenCount": 5,
                "totalTokenCount": 15
            },
            "modelVersion": "gemini-2.0-flash"
        }"#;

        let resp = parse_gemini_response(body).unwrap();
        assert_eq!(resp.model, "gemini-2.0-flash");
        assert_eq!(resp.stop_reason, Some(StopReason::Stop));
        assert_eq!(resp.usage.input_tokens, 10);
        assert_eq!(resp.usage.output_tokens, 5);
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::Text { text, .. } = &resp.content[0] {
            assert_eq!(text, "Hello world");
        } else {
            panic!("expected Text block");
        }
    }

    #[test]
    fn test_parse_gemini_response_function_call() {
        let body = br#"{
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "get_weather",
                            "args": {"city": "Tokyo"}
                        }
                    }],
                    "role": "model"
                },
                "finishReason": "FUNCTION_CALL"
            }],
            "usageMetadata": {"promptTokenCount": 10, "candidatesTokenCount": 20}
        }"#;

        let resp = parse_gemini_response(body).unwrap();
        assert_eq!(resp.stop_reason, Some(StopReason::ToolUse));
        assert_eq!(resp.content.len(), 1);
        if let ContentBlock::ToolUse { name, input, id } = &resp.content[0] {
            assert_eq!(name, "get_weather");
            assert_eq!(input["city"], "Tokyo");
            assert!(id.starts_with("call_")); // synthetic ID
        } else {
            panic!("expected ToolUse block");
        }
    }

    #[test]
    fn test_parse_gemini_response_thinking() {
        let body = br#"{
            "candidates": [{
                "content": {
                    "parts": [
                        {"text": "Let me think about this...", "thought": true},
                        {"text": "The answer is 42"}
                    ],
                    "role": "model"
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 5,
                "candidatesTokenCount": 15,
                "thoughtsTokenCount": 100
            }
        }"#;

        let resp = parse_gemini_response(body).unwrap();
        assert_eq!(resp.content.len(), 2);
        if let ContentBlock::Thinking { thinking, .. } = &resp.content[0] {
            assert_eq!(thinking, "Let me think about this...");
        } else {
            panic!("expected Thinking block");
        }
        if let ContentBlock::Text { text, .. } = &resp.content[1] {
            assert_eq!(text, "The answer is 42");
        } else {
            panic!("expected Text block");
        }
        assert_eq!(resp.usage.thinking_tokens, Some(100));
    }

    #[test]
    fn test_gemini_finish_reason_mapping() {
        assert_eq!(gemini_finish_reason("STOP"), StopReason::Stop);
        assert_eq!(gemini_finish_reason("MAX_TOKENS"), StopReason::MaxTokens);
        assert_eq!(gemini_finish_reason("FUNCTION_CALL"), StopReason::ToolUse);
        assert_eq!(gemini_finish_reason("SAFETY"), StopReason::ContentFilter);
        assert_eq!(
            gemini_finish_reason("RECITATION"),
            StopReason::ContentFilter
        );
        assert_eq!(gemini_finish_reason("UNKNOWN"), StopReason::Stop);
    }

    #[test]
    fn test_parse_gemini_response_no_model_version() {
        let body = br#"{
            "candidates": [{
                "content": {"parts": [{"text": "Hi"}], "role": "model"},
                "finishReason": "STOP"
            }],
            "usageMetadata": {"promptTokenCount": 5, "candidatesTokenCount": 2}
        }"#;

        let resp = parse_gemini_response(body).unwrap();
        // model should be empty when modelVersion is absent
        assert_eq!(resp.model, "");
        assert!(resp.id.starts_with("gemini_"));
    }

    #[test]
    fn test_gemini_request_image() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![UniversalMessage::with_blocks(
                Role::User,
                vec![
                    ContentBlock::Text {
                        text: "What is this?".into(),
                        cache_control: None,
                        annotations: None,
                    },
                    ContentBlock::Image {
                        source: ImageSource::Base64 {
                            data: "iVBOR...".into(),
                            media_type: Some("image/png".into()),
                        },
                    },
                ],
            )],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();

        let parts = json["contents"][0]["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0]["text"], "What is this?");
        assert_eq!(parts[1]["inlineData"]["mimeType"], "image/png");
        assert_eq!(parts[1]["inlineData"]["data"], "iVBOR...");
    }

    // ── Multimodal: Audio + Document ──

    #[test]
    fn test_gemini_audio_base64() {
        let req = UniversalRequest {
            model: "gemini-pro".into(),
            messages: vec![UniversalMessage::with_blocks(
                Role::User,
                vec![
                    ContentBlock::Text {
                        text: "Transcribe this".into(),
                        cache_control: None,
                        annotations: None,
                    },
                    ContentBlock::Audio {
                        source: AudioSource::Base64 {
                            data: "AAAA...".into(),
                            media_type: Some("audio/wav".into()),
                        },
                        format: None,
                    },
                ],
            )],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();
        let parts = json["contents"][0]["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1]["inlineData"]["mimeType"], "audio/wav");
        assert_eq!(parts[1]["inlineData"]["data"], "AAAA...");
    }

    #[test]
    fn test_gemini_audio_format_to_mime() {
        let req = UniversalRequest {
            model: "gemini-pro".into(),
            messages: vec![UniversalMessage::with_blocks(
                Role::User,
                vec![ContentBlock::Audio {
                    source: AudioSource::Base64 {
                        data: "data".into(),
                        media_type: None,
                    },
                    format: Some("mp3".into()),
                }],
            )],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();
        let parts = json["contents"][0]["parts"].as_array().unwrap();
        assert_eq!(parts[0]["inlineData"]["mimeType"], "audio/mp3");
    }

    #[test]
    fn test_gemini_document_base64() {
        let req = UniversalRequest {
            model: "gemini-pro".into(),
            messages: vec![UniversalMessage::with_blocks(
                Role::User,
                vec![ContentBlock::Document {
                    source: DocumentSource::Base64 {
                        data: "JVBERi0...".into(),
                        media_type: Some("application/pdf".into()),
                    },
                    title: Some("report.pdf".into()),
                    media_type: None,
                }],
            )],
            ..Default::default()
        };

        let body = to_gemini_request_body(&req).unwrap();
        let json: Value = serde_json::from_slice(&body).unwrap();
        let parts = json["contents"][0]["parts"].as_array().unwrap();
        assert_eq!(parts[0]["inlineData"]["mimeType"], "application/pdf");
        assert_eq!(parts[0]["inlineData"]["data"], "JVBERi0...");
    }

    #[test]
    fn test_responses_parse_audio_content() {
        let content = serde_json::json!([
            {"type": "input_text", "text": "Listen to this"},
            {"type": "input_audio", "data": "AAAA...", "format": "wav"}
        ]);
        let blocks = parse_responses_content(Some(content));
        assert_eq!(blocks.len(), 2);
        assert!(
            matches!(&blocks[1], ContentBlock::Audio { format, .. } if format.as_deref() == Some("wav"))
        );
    }

    #[test]
    fn test_responses_parse_file_content_base64() {
        let content = serde_json::json!([
            {"type": "input_file", "data": "JVBERi0...", "mime_type": "application/pdf", "filename": "report.pdf"}
        ]);
        let blocks = parse_responses_content(Some(content));
        assert_eq!(blocks.len(), 1);
        assert!(
            matches!(&blocks[0], ContentBlock::Document { title, media_type, .. }
                if title.as_deref() == Some("report.pdf") && media_type.as_deref() == Some("application/pdf")
            )
        );
    }

    #[test]
    fn test_responses_parse_file_content_url() {
        let content = serde_json::json!([
            {"type": "input_file", "url": "https://example.com/doc.pdf", "filename": "doc.pdf"}
        ]);
        let blocks = parse_responses_content(Some(content));
        assert_eq!(blocks.len(), 1);
        assert!(matches!(&blocks[0], ContentBlock::Document {
            source: DocumentSource::Url { url }, ..
        } if url == "https://example.com/doc.pdf"));
    }

    #[test]
    fn test_anthropic_parse_document_block() {
        let body = serde_json::json!({
            "model": "claude-sonnet-4-20250514",
            "max_tokens": 1024,
            "messages": [{
                "role": "user",
                "content": [{
                    "type": "document",
                    "source": {
                        "type": "base64",
                        "data": "JVBERi0...",
                        "media_type": "application/pdf"
                    },
                    "title": "report.pdf"
                }]
            }]
        });
        let req = parse_anthropic_request(serde_json::to_vec(&body).unwrap().as_slice()).unwrap();
        assert_eq!(req.messages.len(), 1);
        assert!(
            matches!(&req.messages[0].content[0], ContentBlock::Document {
            title, media_type, ..
        } if title.as_deref() == Some("report.pdf") && media_type.as_deref() == Some("application/pdf"))
        );
    }

    #[test]
    fn test_anthropic_response_document_outbound() {
        let resp = UniversalResponse {
            id: "msg_1".into(),
            model: "claude-sonnet-4-20250514".into(),
            content: vec![ContentBlock::Document {
                source: DocumentSource::Base64 {
                    data: "JVBERi0...".into(),
                    media_type: Some("application/pdf".into()),
                },
                title: Some("output.pdf".into()),
                media_type: Some("application/pdf".into()),
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };
        let (json, _) = to_anthropic_response(&resp, ConversionPolicy::Graceful).unwrap();
        let content = json["content"].as_array().unwrap();
        assert_eq!(content.len(), 1);
        assert_eq!(content[0]["type"], "document");
        assert_eq!(content[0]["source"]["type"], "base64");
        assert_eq!(content[0]["source"]["data"], "JVBERi0...");
        assert_eq!(content[0]["title"], "output.pdf");
    }

    #[test]
    fn test_anthropic_response_image_outbound() {
        let resp = UniversalResponse {
            id: "msg_1".into(),
            model: "claude-sonnet-4-20250514".into(),
            content: vec![ContentBlock::Image {
                source: ImageSource::Base64 {
                    data: "iVBOR...".into(),
                    media_type: Some("image/png".into()),
                },
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };
        let (json, _) = to_anthropic_response(&resp, ConversionPolicy::Graceful).unwrap();
        let content = json["content"].as_array().unwrap();
        assert_eq!(content.len(), 1);
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["source"]["type"], "base64");
        assert_eq!(content[0]["source"]["media_type"], "image/png");
    }

    // ── Usage enrichment tests ──

    #[test]
    fn test_openai_reasoning_tokens_parsed() {
        let json = r#"{
            "id": "chatcmpl-1",
            "model": "o3-mini",
            "choices": [{"message": {"content": "result"}, "finish_reason": "stop"}],
            "usage": {
                "prompt_tokens": 100,
                "completion_tokens": 50,
                "completion_tokens_details": {
                    "reasoning_tokens": 30
                }
            }
        }"#;
        let resp = parse_openai_response_str(json).unwrap();
        assert_eq!(resp.usage.thinking_tokens, Some(30));
        assert_eq!(resp.usage.input_tokens, 100);
        assert_eq!(resp.usage.output_tokens, 50);
    }

    #[test]
    fn test_openai_reasoning_tokens_absent() {
        let json = r#"{
            "id": "chatcmpl-1",
            "model": "gpt-4",
            "choices": [{"message": {"content": "hi"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5}
        }"#;
        let resp = parse_openai_response_str(json).unwrap();
        assert_eq!(resp.usage.thinking_tokens, None);
    }

    #[test]
    fn test_responses_search_queries_counted() {
        let json = r#"{
            "id": "resp_1",
            "model": "gpt-4o",
            "status": "completed",
            "output": [
                {"type": "web_search_call", "id": "ws_1", "status": "completed"},
                {"type": "web_search_call", "id": "ws_2", "status": "completed"},
                {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "found it"}]}
            ],
            "usage": {"input_tokens": 100, "output_tokens": 50}
        }"#;
        let resp = parse_responses_response(json.as_bytes()).unwrap();
        assert_eq!(resp.usage.search_queries, Some(2));
    }

    #[test]
    fn test_responses_no_search_queries() {
        let json = r#"{
            "id": "resp_1",
            "model": "gpt-4o",
            "status": "completed",
            "output": [
                {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "hello"}]}
            ],
            "usage": {"input_tokens": 10, "output_tokens": 5}
        }"#;
        let resp = parse_responses_response(json.as_bytes()).unwrap();
        assert_eq!(resp.usage.search_queries, None);
    }

    #[test]
    fn test_anthropic_thinking_tokens_forward_compat() {
        let json = r#"{
            "id": "msg_1",
            "model": "claude-sonnet-4-20260514",
            "content": [{"type": "text", "text": "hi"}],
            "stop_reason": "end_turn",
            "usage": {
                "input_tokens": 100,
                "output_tokens": 50,
                "thinking_tokens": 200,
                "cache_creation_input_tokens": 10,
                "cache_read_input_tokens": 5
            }
        }"#;
        let resp = parse_anthropic_response(json.as_bytes()).unwrap();
        assert_eq!(resp.usage.thinking_tokens, Some(200));
        assert_eq!(resp.usage.cache_creation_tokens, Some(10));
        assert_eq!(resp.usage.cache_read_tokens, Some(5));
    }

    // ── ProviderMetadata tests ──

    #[test]
    fn test_openai_provider_metadata_system_fingerprint() {
        let json = r#"{
            "id": "chatcmpl-1",
            "model": "gpt-4o",
            "system_fingerprint": "fp_abc123",
            "created": 1700000000,
            "choices": [{"message": {"content": "hi"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5}
        }"#;
        let resp = parse_openai_response_str(json).unwrap();
        let meta = resp.provider_metadata.unwrap();
        assert_eq!(meta["provider"], "openai");
        assert_eq!(meta["data"]["system_fingerprint"], "fp_abc123");
        assert_eq!(meta["data"]["created"], 1700000000u64);
    }

    #[test]
    fn test_openai_provider_metadata_none_when_empty() {
        let json = r#"{
            "id": "chatcmpl-1",
            "model": "gpt-4",
            "choices": [{"message": {"content": "hi"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5}
        }"#;
        let resp = parse_openai_response_str(json).unwrap();
        assert!(resp.provider_metadata.is_none());
    }

    #[test]
    fn test_gemini_provider_metadata_model_version() {
        let json = r#"{
            "candidates": [{"content": {"parts": [{"text": "hello"}]}, "finishReason": "STOP"}],
            "usageMetadata": {"promptTokenCount": 10, "candidatesTokenCount": 5},
            "modelVersion": "gemini-2.0-flash-001"
        }"#;
        let resp = parse_gemini_response(json.as_bytes()).unwrap();
        let meta = resp.provider_metadata.unwrap();
        assert_eq!(meta["provider"], "gemini");
        assert_eq!(meta["data"]["model_version"], "gemini-2.0-flash-001");
    }

    // ── to_openai_request_body tests ──

    #[test]
    fn test_openai_body_merges_system_to_messages() {
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            system: Some(vec![ContentBlock::Text {
                text: "You are a helpful assistant.".into(),
                cache_control: None,
                annotations: None,
            }]),
            ..Default::default()
        };
        let body_bytes = to_openai_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "system");
        assert_eq!(messages[0]["content"], "You are a helpful assistant.");
        assert_eq!(messages[1]["role"], "user");
        // system field should be removed
        assert!(body.get("system").is_none());
    }

    #[test]
    fn test_openai_body_passes_through_without_system() {
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            ..Default::default()
        };
        let body_bytes = to_openai_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(body["model"], "gpt-4");
        assert!(body.get("system").is_none());
    }

    #[test]
    fn test_openai_body_strips_non_openai_fields() {
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            system: Some(vec![ContentBlock::Text {
                text: "sys".into(),
                cache_control: None,
                annotations: None,
            }]),
            session_id: Some("sess_123".into()),
            previous_response_id: Some("resp_456".into()),
            store: Some(true),
            thinking: Some(ThinkingConfig {
                enabled: true,
                budget_tokens: Some(8000),
            }),
            ..Default::default()
        };
        let body_bytes = to_openai_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();
        assert!(body.get("session_id").is_none());
        assert!(body.get("previous_response_id").is_none());
        assert!(body.get("store").is_none());
        assert!(body.get("thinking").is_none());
    }

    // ── provider_params tests ──

    #[test]
    fn test_openai_body_provider_params_merged() {
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            provider_params: Some(serde_json::json!({
                "frequency_penalty": 0.5,
                "logprobs": true,
            })),
            ..Default::default()
        };
        let body_bytes = to_openai_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();
        // provider_params should be merged, not nested
        assert_eq!(body["frequency_penalty"], 0.5);
        assert_eq!(body["logprobs"], true);
        // provider_params key itself should not be in body
        assert!(body.get("provider_params").is_none());
    }

    #[test]
    fn test_responses_provider_params_merged() {
        let req = UniversalRequest {
            model: "gpt-4o".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            provider_params: Some(serde_json::json!({
                "truncation": "auto",
            })),
            ..Default::default()
        };
        let body_bytes = to_responses_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(body["truncation"], "auto");
    }

    #[test]
    fn test_gemini_provider_params_merged() {
        let req = UniversalRequest {
            model: "gemini-2.0-flash".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            provider_params: Some(serde_json::json!({
                "safetySettings": [{"category": "HARM_CATEGORY_SPAM", "threshold": "BLOCK_NONE"}],
            })),
            ..Default::default()
        };
        let body_bytes = to_gemini_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();
        assert!(body["safetySettings"].is_array());
    }

    // ── to_anthropic_request_body tests ──

    #[test]
    fn test_anthropic_body_basic() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            max_tokens: Some(1024),
            temperature: Some(0.7),
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        assert_eq!(body["model"], "claude-sonnet-4-20250514");
        assert_eq!(body["max_tokens"], 1024);
        // f32 0.7 serializes with float precision; check approximate
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"][0]["type"], "text");
        assert_eq!(body["messages"][0]["content"][0]["text"], "Hello");
    }

    #[test]
    fn test_anthropic_body_system_with_cache_control() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            system: Some(vec![ContentBlock::Text {
                text: "You are helpful".into(),
                cache_control: Some(CacheControl {
                    control_type: "ephemeral".into(),
                }),
                annotations: None,
            }]),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        assert!(body["system"].is_array());
        assert_eq!(body["system"][0]["type"], "text");
        assert_eq!(body["system"][0]["text"], "You are helpful");
        assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
    }

    #[test]
    fn test_anthropic_body_thinking_config() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            messages: vec![UniversalMessage::text(Role::User, "Think about this")],
            thinking: Some(ThinkingConfig {
                enabled: true,
                budget_tokens: Some(10000),
            }),
            max_tokens: Some(16000),
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        assert_eq!(body["thinking"]["type"], "enabled");
        assert_eq!(body["thinking"]["budget_tokens"], 10000);
        assert_eq!(body["max_tokens"], 16000);
    }

    #[test]
    fn test_anthropic_body_tools_and_tool_choice() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            messages: vec![UniversalMessage::text(Role::User, "What's the weather?")],
            tools: Some(vec![ToolDefinition::Function {
                name: "get_weather".into(),
                description: "Get weather".into(),
                parameters: serde_json::json!({"type": "object", "properties": {"city": {"type": "string"}}}),
                strict: None,
                cache_control: None,
            }]),
            tool_choice: Some(ToolChoice::Mode("auto".into())),
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        assert_eq!(body["tools"][0]["name"], "get_weather");
        assert_eq!(body["tools"][0]["description"], "Get weather");
        // Anthropic uses input_schema, not parameters
        assert!(body["tools"][0]["input_schema"].is_object());
        assert_eq!(body["tool_choice"]["type"], "auto");
    }

    #[test]
    fn test_anthropic_body_stop_sequences() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            stop: Some(vec!["STOP".into(), "END".into()]),
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        assert_eq!(body["stop_sequences"][0], "STOP");
        assert_eq!(body["stop_sequences"][1], "END");
    }

    #[test]
    fn test_anthropic_body_system_role_messages_merged() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            system: Some(vec![ContentBlock::Text {
                text: "Top-level system".into(),
                cache_control: None,
                annotations: None,
            }]),
            messages: vec![
                UniversalMessage {
                    role: Role::System,
                    content: vec![ContentBlock::Text {
                        text: "Extra system".into(),
                        cache_control: None,
                        annotations: None,
                    }],
                    name: None,
                    metadata: None,
                },
                UniversalMessage::text(Role::User, "Hi"),
            ],
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        // System messages should be in the system array, not in messages
        assert_eq!(body["system"].as_array().unwrap().len(), 2);
        // Only user message should be in messages
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["role"], "user");
    }

    #[test]
    fn test_anthropic_body_provider_params() {
        let req = UniversalRequest {
            model: "claude-sonnet-4-20250514".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hi")],
            provider_params: Some(serde_json::json!({
                "metadata": {"user_id": "abc123"},
            })),
            ..Default::default()
        };
        let body_bytes = to_anthropic_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        assert_eq!(body["metadata"]["user_id"], "abc123");
    }

    // ── Fix: thinking blocks preserved in OpenAI response format ──

    #[test]
    fn test_openai_response_preserves_thinking_blocks() {
        let resp = UniversalResponse {
            id: "resp_1".into(),
            model: "claude-sonnet-4".into(),
            content: vec![
                ContentBlock::Thinking {
                    thinking: "Let me think step by step...".into(),
                    signature: Some("sig_abc".into()),
                    summary: None,
                    redacted: false,
                },
                ContentBlock::Text {
                    text: "The answer is 42.".into(),
                    cache_control: None,
                    annotations: None,
                },
            ],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 50,
                thinking_tokens: Some(30),
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (openai_json, _) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        let msg = &openai_json["choices"][0]["message"];
        assert_eq!(msg["content"], "The answer is 42.");
        assert_eq!(msg["reasoning_content"], "Let me think step by step...");
    }

    #[test]
    fn test_openai_response_omits_redacted_thinking() {
        let resp = UniversalResponse {
            id: "resp_2".into(),
            model: "o1".into(),
            content: vec![
                ContentBlock::Thinking {
                    thinking: String::new(),
                    signature: None,
                    summary: None,
                    redacted: true,
                },
                ContentBlock::Text {
                    text: "Result".into(),
                    cache_control: None,
                    annotations: None,
                },
            ],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (openai_json, _) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        let msg = &openai_json["choices"][0]["message"];
        assert_eq!(msg["content"], "Result");
        // Redacted thinking should not appear
        assert!(msg.get("reasoning_content").is_none());
    }

    #[test]
    fn test_openai_response_no_thinking_omits_field() {
        let resp = UniversalResponse {
            id: "resp_3".into(),
            model: "gpt-4".into(),
            content: vec![ContentBlock::Text {
                text: "Hello".into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (openai_json, _) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        let msg = &openai_json["choices"][0]["message"];
        // No reasoning_content field when no thinking blocks
        assert!(msg.get("reasoning_content").is_none());
    }

    // ── Fix: parse reasoning_content from OpenAI response ──

    #[test]
    fn test_parse_openai_response_with_reasoning_content() {
        let json = r#"{
            "id": "chatcmpl-abc",
            "object": "chat.completion",
            "created": 1700000000,
            "model": "deepseek-r1",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "The answer is 42.",
                    "reasoning_content": "Let me work through this..."
                },
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 10, "completion_tokens": 50}
        }"#;

        let resp = parse_openai_response_str(json).unwrap();
        assert_eq!(resp.content.len(), 2);
        // Thinking block comes first
        match &resp.content[0] {
            ContentBlock::Thinking { thinking, .. } => {
                assert_eq!(thinking, "Let me work through this...");
            }
            _ => panic!("expected Thinking block"),
        }
        // Then text
        match &resp.content[1] {
            ContentBlock::Text { text, .. } => {
                assert_eq!(text, "The answer is 42.");
            }
            _ => panic!("expected Text block"),
        }
    }

    // ── Fix: StopReason::Error maps to "error" ──

    #[test]
    fn test_openai_response_error_finish_reason() {
        let resp = UniversalResponse {
            id: "resp_err".into(),
            model: "gpt-4".into(),
            content: vec![],
            stop_reason: Some(StopReason::Error),
            usage: Usage::default(),
            status: None,
            provider_metadata: None,
            ..Default::default()
        };

        let (openai_json, _) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        assert_eq!(openai_json["choices"][0]["finish_reason"], "error");
    }

    #[test]
    fn test_parse_openai_response_error_finish_reason() {
        let json = r#"{
            "id": "chatcmpl-err",
            "object": "chat.completion",
            "created": 1700000000,
            "model": "gpt-4",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": ""},
                "finish_reason": "error"
            }],
            "usage": {"prompt_tokens": 5, "completion_tokens": 0}
        }"#;

        let resp = parse_openai_response_str(json).unwrap();
        assert_eq!(resp.stop_reason, Some(StopReason::Error));
    }

    // ── Fix: fast path converts tool blocks ──

    #[test]
    fn test_openai_body_tool_blocks_use_slow_path() {
        // Request with ToolUse blocks but no system/provider_params/etc.
        // Should still convert ToolUse → tool_calls sibling format.
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![
                UniversalMessage::text(Role::User, "What's the weather?"),
                UniversalMessage::with_blocks(
                    Role::Assistant,
                    vec![ContentBlock::ToolUse {
                        id: "call_1".into(),
                        name: "get_weather".into(),
                        input: serde_json::json!({"city": "Beijing"}),
                    }],
                ),
                UniversalMessage::with_blocks(
                    Role::User,
                    vec![ContentBlock::ToolResult {
                        tool_use_id: "call_1".into(),
                        content: vec![ToolResultContent::Text {
                            text: "Sunny, 25°C".into(),
                        }],
                        is_error: None,
                    }],
                ),
            ],
            // All Orthic-specific fields are None → would hit fast path without the fix
            ..Default::default()
        };

        let body_bytes = to_openai_request_body(&req).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();

        let messages = body["messages"].as_array().unwrap();

        // Assistant message should have tool_calls as sibling, not in content
        let assistant = &messages[1];
        assert_eq!(assistant["role"], "assistant");
        assert!(assistant["tool_calls"].is_array());
        assert_eq!(
            assistant["tool_calls"][0]["function"]["name"],
            "get_weather"
        );

        // ToolResult should become role:"tool" message
        let tool_msg = &messages[2];
        assert_eq!(tool_msg["role"], "tool");
        assert_eq!(tool_msg["tool_call_id"], "call_1");
        assert_eq!(tool_msg["content"], "Sunny, 25°C");
    }

    // ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
    // ConversionPolicy tests
    // ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

    /// Build a response containing an unconvertible Image block.
    fn response_with_image() -> UniversalResponse {
        UniversalResponse {
            id: "resp_test".into(),
            model: "gpt-4".into(),
            content: vec![
                ContentBlock::Text {
                    text: "Here is the image:".into(),
                    cache_control: None,
                    annotations: None,
                },
                ContentBlock::Image {
                    source: crate::ImageSource::Base64 {
                        data: "iVBOR...".into(),
                        media_type: Some("image/png".into()),
                    },
                },
            ],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn test_record_drop_strict_returns_error() {
        let mut report = ConversionReport::default();
        let result = record_drop(
            "image",
            "not representable",
            ConversionPolicy::Strict,
            &mut report,
        );
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("image"),
            "error should mention block type: {err}"
        );
        assert!(report.dropped.is_empty(), "strict should not record drops");
    }

    #[test]
    fn test_record_drop_graceful_records() {
        let mut report = ConversionReport::default();
        let result = record_drop(
            "image",
            "not representable",
            ConversionPolicy::Graceful,
            &mut report,
        );
        assert!(result.is_ok());
        assert_eq!(report.dropped.len(), 1);
        assert_eq!(report.dropped[0].0, "image");
    }

    #[test]
    fn test_record_drop_silent_ignores() {
        let mut report = ConversionReport::default();
        let result = record_drop(
            "image",
            "not representable",
            ConversionPolicy::Silent,
            &mut report,
        );
        assert!(result.is_ok());
        assert!(report.dropped.is_empty(), "silent should not record drops");
    }

    #[test]
    fn test_to_openai_response_strict_rejects_image() {
        let resp = response_with_image();
        let result = to_openai_response(&resp, ConversionPolicy::Strict);
        assert!(
            result.is_err(),
            "strict should reject unconvertible image block"
        );
    }

    #[test]
    fn test_to_openai_response_graceful_reports_image() {
        let resp = response_with_image();
        let (val, report) = to_openai_response(&resp, ConversionPolicy::Graceful).unwrap();
        // Text should be present
        let text = val["choices"][0]["message"]["content"].as_str().unwrap();
        assert!(text.contains("Here is the image"));
        // Image should be reported as dropped
        assert!(!report.is_clean());
        assert!(report.header_value().contains("image"));
    }

    #[test]
    fn test_to_openai_response_silent_no_report() {
        let resp = response_with_image();
        let (_val, report) = to_openai_response(&resp, ConversionPolicy::Silent).unwrap();
        assert!(report.is_clean(), "silent should produce clean report");
    }

    #[test]
    fn test_to_anthropic_response_strict_rejects_image() {
        let resp = response_with_image();
        let result = to_anthropic_response(&resp, ConversionPolicy::Strict);
        // Anthropic supports Image natively, so this should succeed
        assert!(result.is_ok(), "Anthropic supports images natively");
    }

    #[test]
    fn test_conversion_report_header_value_format() {
        let mut report = ConversionReport::default();
        report.dropped.push(("image", "not supported"));
        report.dropped.push(("image", "not supported"));
        report.dropped.push(("audio", "not supported"));
        let header = report.header_value();
        // Should be sorted: "audio(1),image(2)"
        assert_eq!(header, "audio(1),image(2)");
    }

    #[test]
    fn test_to_native_response_returns_result() {
        let resp = UniversalResponse {
            id: "resp_1".into(),
            model: "gpt-4".into(),
            content: vec![ContentBlock::Text {
                text: "Hello".into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            ..Default::default()
        };
        let val = to_native_response(&resp).unwrap();
        assert_eq!(val["orthic_version"], ORTHIC_API_VERSION);
        assert_eq!(val["object"], "orthic.response");
    }
}
