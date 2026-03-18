//! Anthropic native provider using Messages API.
//!
//! Converts UniversalRequest to Anthropic Messages API format and converts
//! responses back — now preserving thinking blocks, tool_use, and signatures.

use crate::traits::ProviderConfig;
use crate::types::*;
use crate::{ChatStream, Provider, ProviderError};
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::{debug_, warn_};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

use crate::HttpsConnector;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Anthropic native provider.
pub struct Anthropic {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl Anthropic {
    pub fn new(cfg: ProviderConfig) -> Self {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("failed to load TLS root certificates - ensure ca-certificates is installed")
            .https_only()
            .enable_http1()
            .enable_http2()
            .build();

        let client = Client::builder(TokioExecutor::new()).build(connector);

        Self {
            cfg,
            client: Arc::new(client),
        }
    }

    pub fn with_api_key(api_key: String) -> Self {
        Self::new(ProviderConfig {
            name: "anthropic".into(),
            base_url: "https://api.anthropic.com".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }

    fn endpoint(&self) -> String {
        format!("{}/v1/messages", self.cfg.base_url.trim_end_matches('/'))
    }

    fn build_request(
        &self,
        body: Vec<u8>,
        has_thinking: bool,
    ) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let api_key = self
            .cfg
            .api_key
            .as_ref()
            .ok_or_else(|| ProviderError::Auth("API key required".into()))?;

        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(self.endpoint())
            .header("content-type", "application/json")
            .header("x-api-key", api_key)
            .header("anthropic-version", ANTHROPIC_VERSION);

        // Enable interleaved thinking when thinking blocks are present
        if has_thinking {
            builder = builder.header("anthropic-beta", "interleaved-thinking-2025-05-14");
        }

        builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    async fn do_request(
        &self,
        body: Vec<u8>,
        has_thinking: bool,
    ) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(body, has_thinking)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), timeout_ms = self.cfg.timeout_ms, "sending anthropic request");

        let resp = timeout(timeout_duration, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();
        let body = timeout(
            timeout_duration,
            crate::collect_body_limited(resp.into_body()),
        )
        .await
        .map_err(|_| ProviderError::Timeout)??;

        Ok((status, body))
    }

    fn parse_response(status: StatusCode, body: Bytes) -> Result<UniversalResponse, ProviderError> {
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::RateLimited);
        }

        if !status.is_success() {
            return Err(ProviderError::Request(format!(
                "status {}: {}",
                status,
                String::from_utf8_lossy(&body)
            )));
        }

        crate::wire::parse_anthropic_response(&body).map_err(|e| {
            ProviderError::Request(format!(
                "parse error: {} body: {}",
                e,
                String::from_utf8_lossy(&body)
            ))
        })
    }

    fn is_retryable(status: StatusCode) -> bool {
        status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS
    }

    fn retry_delay(&self, attempt: u32) -> Duration {
        let delay = self.cfg.retry_base_ms * 2u64.pow(attempt);
        let capped = delay.min(self.cfg.retry_cap_ms);
        // Apply jitter (0.7x - 1.3x) to prevent thundering herd on retries.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let jitter = 0.7 + (nanos % 600) as f64 / 1000.0;
        Duration::from_millis((capped as f64 * jitter) as u64)
    }

    /// Check if request contains thinking blocks (for beta header).
    fn has_thinking_content(req: &UniversalRequest) -> bool {
        req.thinking.as_ref().is_some_and(|t| t.enabled)
            || req.messages.iter().any(|m| {
                m.content
                    .iter()
                    .any(|b| matches!(b, ContentBlock::Thinking { .. }))
            })
    }
}

#[async_trait::async_trait]
impl Provider for Anthropic {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, req: &UniversalRequest) -> Result<UniversalResponse, ProviderError> {
        let has_thinking = Self::has_thinking_content(req);
        let body = crate::wire::to_anthropic_request_body(req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        for attempt in 0..=self.cfg.max_retries {
            if attempt > 0 {
                let delay = self.retry_delay(attempt - 1);
                debug_!(
                    attempt,
                    delay_ms = delay.as_millis(),
                    "retrying anthropic request"
                );
                tokio::time::sleep(delay).await;
            }

            match self.do_request(body.clone(), has_thinking).await {
                Ok((status, resp_body)) => {
                    if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                        warn_!(status = %status, attempt, "retryable anthropic error");
                        last_err = ProviderError::Request(format!(
                            "status {}: {}",
                            status,
                            String::from_utf8_lossy(&resp_body)
                        ));
                        continue;
                    }
                    return Self::parse_response(status, resp_body);
                }
                Err(ProviderError::Timeout) if attempt < self.cfg.max_retries => {
                    warn_!(attempt, "anthropic request timeout, retrying");
                    last_err = ProviderError::Timeout;
                    continue;
                }
                Err(e) => {
                    if matches!(&e, ProviderError::Request(_)) && attempt < self.cfg.max_retries {
                        warn_!(attempt, error = %e, "anthropic connection error, retrying");
                        last_err = e;
                        continue;
                    }
                    return Err(e);
                }
            }
        }

        Err(last_err)
    }

    async fn chat_stream(&self, req: &UniversalRequest) -> Result<ChatStream, ProviderError> {
        let has_thinking = Self::has_thinking_content(req);
        let mut stream_req = req.clone();
        stream_req.stream = true;

        let body = crate::wire::to_anthropic_request_body(&stream_req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let connect_timeout = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), "sending anthropic stream request");

        // Retry connection phase only — once streaming starts, do not retry
        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        let resp = 'retry: {
            for attempt in 0..=self.cfg.max_retries {
                if attempt > 0 {
                    let delay = self.retry_delay(attempt - 1);
                    debug_!(
                        attempt,
                        delay_ms = delay.as_millis(),
                        "retrying anthropic stream connection"
                    );
                    tokio::time::sleep(delay).await;
                }

                let request = match self.build_request(body.clone(), has_thinking) {
                    Ok(r) => r,
                    Err(e) => return Err(e),
                };

                match timeout(connect_timeout, self.client.request(request)).await {
                    Ok(Ok(r)) => {
                        let status = r.status();
                        if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                            warn_!(status = %status, attempt, "retryable anthropic stream error");
                            last_err = ProviderError::Request(format!("status {}", status));
                            continue;
                        }
                        break 'retry r;
                    }
                    Ok(Err(e)) if attempt < self.cfg.max_retries => {
                        warn_!(attempt, error = %e, "anthropic stream connection error, retrying");
                        last_err = ProviderError::Request(e.to_string());
                        continue;
                    }
                    Ok(Err(e)) => return Err(ProviderError::Request(e.to_string())),
                    Err(_) if attempt < self.cfg.max_retries => {
                        warn_!(attempt, "anthropic stream connection timeout, retrying");
                        last_err = ProviderError::Timeout;
                        continue;
                    }
                    Err(_) => return Err(ProviderError::Timeout),
                }
            }
            return Err(last_err);
        };

        let status = resp.status();

        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            let body = crate::collect_body_limited(resp.into_body()).await?;
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::RateLimited);
        }

        if !status.is_success() {
            let body = crate::collect_body_limited(resp.into_body()).await?;
            return Err(ProviderError::Request(format!(
                "status {}: {}",
                status,
                String::from_utf8_lossy(&body)
            )));
        }

        // Transform Anthropic SSE to OpenAI-compatible SSE format.
        // Uses scan() to thread mutable state through the stream without Mutex.
        let initial_state = AnthropicScanState {
            stream: AnthropicStreamState {
                model: req.model.clone(),
                blocks: Vec::new(),
                tool_call_count: 0,
            },
            line_buf: crate::wire::stream::SseLineBuffer::new(),
        };

        let stream = resp
            .into_body()
            .into_data_stream()
            .scan(initial_state, |state, result| {
                let out = match result {
                    Ok(bytes) => match state.line_buf.feed(&bytes) {
                        Some(complete) => Some(Ok(Self::convert_stream_chunk_owned(
                            &complete,
                            &mut state.stream,
                        ))),
                        None => None,
                    },
                    Err(e) => Some(Err(ProviderError::Request(e.to_string()))),
                };
                futures::future::ready(Some(out))
            })
            .filter_map(futures::future::ready);

        Ok(Box::pin(stream))
    }
}

/// Combined state for scan()-based streaming without Mutex.
struct AnthropicScanState {
    stream: AnthropicStreamState,
    line_buf: crate::wire::stream::SseLineBuffer,
}

impl Anthropic {
    /// Convert Anthropic SSE events to OpenAI-compatible SSE format.
    ///
    /// Takes mutable state directly (used with scan() instead of Mutex).
    fn convert_stream_chunk_owned(bytes: &[u8], state: &mut AnthropicStreamState) -> Bytes {
        let text = String::from_utf8_lossy(bytes);
        let mut output = String::new();

        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data: ") {
                if data == "[DONE]" {
                    output.push_str("data: [DONE]\n\n");
                    continue;
                }

                match serde_json::from_str::<AnthropicStreamEvent>(data) {
                    Ok(event) => {
                        Self::emit_openai_events(&event, state, &mut output);
                    }
                    Err(_e) => {
                        // Silently skip unparsable events (keepalive, etc.)
                    }
                }
            }
        }

        Bytes::from(output)
    }

    fn now_epoch() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// Emit one SSE chunk to the output buffer.
    fn emit_chunk(output: &mut String, chunk: &OpenAIStreamChunk) {
        if let Ok(json) = serde_json::to_string(chunk) {
            output.push_str("data: ");
            output.push_str(&json);
            output.push_str("\n\n");
        }
    }

    /// Build a minimal OpenAI stream chunk with the given delta.
    fn make_chunk(
        model: &str,
        delta: OpenAIDelta,
        finish_reason: Option<&str>,
        usage: Option<OpenAIStreamUsage>,
    ) -> OpenAIStreamChunk {
        OpenAIStreamChunk {
            id: "chatcmpl-stream".to_string(),
            object: "chat.completion.chunk".to_string(),
            created: Self::now_epoch(),
            model: model.to_string(),
            choices: vec![OpenAIStreamChoice {
                index: 0,
                delta,
                finish_reason: finish_reason.map(String::from),
            }],
            usage,
        }
    }

    /// Convert a single Anthropic SSE event to OpenAI SSE, appending to output.
    fn emit_openai_events(
        event: &AnthropicStreamEvent,
        state: &mut AnthropicStreamState,
        output: &mut String,
    ) {
        match event.event_type.as_str() {
            "message_start" => {
                if let Some(ref msg) = event.message {
                    if let Some(ref model) = msg.model {
                        state.model = model.clone();
                    }
                }
                Self::emit_chunk(
                    output,
                    &Self::make_chunk(
                        &state.model,
                        OpenAIDelta {
                            role: Some("assistant".into()),
                            content: None,
                            reasoning_content: None,
                            tool_calls: None,
                        },
                        None,
                        None,
                    ),
                );
            }

            "content_block_start" => {
                let idx = event.index.unwrap_or(0) as usize;
                let cb = match &event.content_block {
                    Some(cb) => cb,
                    None => return,
                };

                // Record block metadata
                while state.blocks.len() <= idx {
                    state.blocks.push(BlockInfo::default());
                }
                state.blocks[idx].block_type = cb.block_type.clone();

                if cb.block_type == "tool_use" {
                    let tc_idx = state.tool_call_count;
                    state.tool_call_count += 1;
                    state.blocks[idx].tool_call_index = tc_idx;
                    state.blocks[idx].tool_use_id = cb.id.clone().unwrap_or_default();
                    state.blocks[idx].tool_use_name = cb.name.clone().unwrap_or_default();

                    // Emit initial tool_call with id and name
                    Self::emit_chunk(
                        output,
                        &Self::make_chunk(
                            &state.model,
                            OpenAIDelta {
                                role: None,
                                content: None,
                                reasoning_content: None,
                                tool_calls: Some(vec![OpenAIStreamToolCall {
                                    index: tc_idx,
                                    id: Some(state.blocks[idx].tool_use_id.clone()),
                                    call_type: Some("function".into()),
                                    function: Some(OpenAIStreamFunction {
                                        name: Some(state.blocks[idx].tool_use_name.clone()),
                                        arguments: Some(String::new()),
                                    }),
                                }]),
                            },
                            None,
                            None,
                        ),
                    );
                }
            }

            "content_block_delta" => {
                let idx = event.index.unwrap_or(0) as usize;
                let delta = match &event.delta {
                    Some(d) => d,
                    None => return,
                };
                let delta_type = delta.delta_type.as_deref().unwrap_or("");

                match delta_type {
                    "text_delta" => {
                        if let Some(text) = &delta.text {
                            Self::emit_chunk(
                                output,
                                &Self::make_chunk(
                                    &state.model,
                                    OpenAIDelta {
                                        role: None,
                                        content: Some(text.clone()),
                                        reasoning_content: None,
                                        tool_calls: None,
                                    },
                                    None,
                                    None,
                                ),
                            );
                        }
                    }
                    "thinking_delta" => {
                        if let Some(thinking) = &delta.thinking {
                            Self::emit_chunk(
                                output,
                                &Self::make_chunk(
                                    &state.model,
                                    OpenAIDelta {
                                        role: None,
                                        content: None,
                                        reasoning_content: Some(thinking.clone()),
                                        tool_calls: None,
                                    },
                                    None,
                                    None,
                                ),
                            );
                        }
                    }
                    "input_json_delta" => {
                        if let Some(json_str) = &delta.partial_json {
                            let tc_idx = state
                                .blocks
                                .get(idx)
                                .map(|b| b.tool_call_index)
                                .unwrap_or(0);
                            Self::emit_chunk(
                                output,
                                &Self::make_chunk(
                                    &state.model,
                                    OpenAIDelta {
                                        role: None,
                                        content: None,
                                        reasoning_content: None,
                                        tool_calls: Some(vec![OpenAIStreamToolCall {
                                            index: tc_idx,
                                            id: None,
                                            call_type: None,
                                            function: Some(OpenAIStreamFunction {
                                                name: None,
                                                arguments: Some(json_str.clone()),
                                            }),
                                        }]),
                                    },
                                    None,
                                    None,
                                ),
                            );
                        }
                    }
                    _ => {}
                }
            }

            "message_delta" => {
                let stop_reason = event.delta.as_ref().and_then(|d| d.stop_reason.as_deref());
                let finish_reason = stop_reason.map(|r| match r {
                    "end_turn" | "stop_sequence" => "stop",
                    "max_tokens" => "length",
                    "tool_use" => "tool_calls",
                    _ => "stop",
                });

                let usage = event.usage.as_ref().map(|u| {
                    let input = u.input_tokens.unwrap_or(0);
                    let output = u.output_tokens.unwrap_or(0);
                    OpenAIStreamUsage {
                        prompt_tokens: input,
                        completion_tokens: output,
                        total_tokens: input + output,
                    }
                });

                Self::emit_chunk(
                    output,
                    &Self::make_chunk(
                        &state.model,
                        OpenAIDelta {
                            role: None,
                            content: None,
                            reasoning_content: None,
                            tool_calls: None,
                        },
                        finish_reason,
                        usage,
                    ),
                );
            }

            "message_stop" => {
                output.push_str("data: [DONE]\n\n");
            }

            // content_block_stop, ping, etc. — no action needed
            _ => {}
        }
    }
}

// ── Anthropic streaming types ──

#[derive(Debug, Deserialize)]
struct AnthropicStreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    #[serde(default)]
    delta: Option<StreamDelta>,
    #[serde(default)]
    message: Option<StreamMessage>,
    #[serde(default)]
    usage: Option<StreamUsage>,
    /// Present on content_block_start events.
    #[serde(default)]
    content_block: Option<StreamContentBlock>,
    /// Block index for content_block_start / content_block_delta.
    #[serde(default)]
    index: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct StreamMessage {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    usage: Option<StreamUsage>,
}

#[derive(Debug, Deserialize)]
struct StreamUsage {
    #[serde(default)]
    input_tokens: Option<u32>,
    #[serde(default)]
    output_tokens: Option<u32>,
}

/// Delta content within content_block_delta or message_delta events.
#[derive(Debug, Deserialize)]
struct StreamDelta {
    #[serde(rename = "type")]
    delta_type: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    thinking: Option<String>,
    #[serde(default)]
    partial_json: Option<String>,
    /// Stop reason in message_delta events.
    #[serde(default)]
    stop_reason: Option<String>,
}

/// Content block metadata from content_block_start events.
#[derive(Debug, Deserialize)]
struct StreamContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

/// Per-block tracking for streaming conversion.
#[derive(Default)]
struct BlockInfo {
    block_type: String,
    tool_use_id: String,
    tool_use_name: String,
    /// Index in OpenAI tool_calls[] array (only for tool_use blocks).
    tool_call_index: u32,
}

/// Shared state across streaming chunks.
struct AnthropicStreamState {
    model: String,
    blocks: Vec<BlockInfo>,
    tool_call_count: u32,
}

// ── OpenAI streaming types (for SSE conversion) ──

#[derive(Debug, Serialize)]
struct OpenAIStreamChunk {
    id: String,
    object: String,
    created: u64,
    model: String,
    choices: Vec<OpenAIStreamChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    usage: Option<OpenAIStreamUsage>,
}

#[derive(Debug, Serialize)]
struct OpenAIStreamUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

#[derive(Debug, Serialize)]
struct OpenAIStreamChoice {
    index: u32,
    delta: OpenAIDelta,
    finish_reason: Option<String>,
}

#[derive(Debug, Serialize)]
struct OpenAIDelta {
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<OpenAIStreamToolCall>>,
}

#[derive(Debug, Serialize)]
struct OpenAIStreamToolCall {
    index: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    call_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<OpenAIStreamFunction>,
}

#[derive(Debug, Serialize)]
struct OpenAIStreamFunction {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    arguments: Option<String>,
}
