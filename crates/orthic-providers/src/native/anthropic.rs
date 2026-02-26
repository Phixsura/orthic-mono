//! Anthropic native provider using Messages API.
//!
//! Converts OpenAI-compatible requests to Anthropic Messages API format
//! and converts responses back to OpenAI format.

use crate::traits::ProviderConfig;
use crate::{
    ChatRequest, ChatResponse, ChatStream, Choice, Message, Provider, ProviderError, Role, Usage,
};
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::debug_;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

const ANTHROPIC_VERSION: &str = "2023-06-01";
const DEFAULT_MAX_TOKENS: u32 = 4096;

/// Anthropic native provider.
pub struct Anthropic {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl Anthropic {
    pub fn new(cfg: ProviderConfig) -> Self {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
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

    fn build_request(&self, body: Vec<u8>) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let api_key = self
            .cfg
            .api_key
            .as_ref()
            .ok_or_else(|| ProviderError::Auth("API key required".into()))?;

        hyper::Request::builder()
            .method("POST")
            .uri(self.endpoint())
            .header("content-type", "application/json")
            .header("x-api-key", api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    fn convert_request(req: &ChatRequest) -> AnthropicRequest {
        let mut system = None;
        let mut messages = Vec::new();

        for msg in &req.messages {
            match msg.role {
                Role::System => {
                    system = Some(msg.content.clone());
                }
                Role::User => {
                    messages.push(AnthropicMessage {
                        role: "user".to_string(),
                        content: msg.content.clone(),
                    });
                }
                Role::Assistant => {
                    messages.push(AnthropicMessage {
                        role: "assistant".to_string(),
                        content: msg.content.clone(),
                    });
                }
            }
        }

        AnthropicRequest {
            model: req.model.clone(),
            messages,
            system,
            max_tokens: req.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS),
            temperature: req.temperature,
            stream: if req.stream { Some(true) } else { None },
        }
    }

    fn convert_response(resp: AnthropicResponse) -> ChatResponse {
        let content = resp
            .content
            .into_iter()
            .filter_map(|c| {
                if c.content_type == "text" {
                    Some(c.text)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("");

        ChatResponse {
            id: resp.id,
            object: "chat.completion".to_string(),
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            model: resp.model,
            choices: vec![Choice {
                index: 0,
                message: Message {
                    role: Role::Assistant,
                    content,
                },
                finish_reason: Some(resp.stop_reason.unwrap_or_else(|| "stop".to_string())),
            }],
            usage: Some(Usage {
                prompt_tokens: resp.usage.input_tokens,
                completion_tokens: resp.usage.output_tokens,
                total_tokens: resp.usage.input_tokens + resp.usage.output_tokens,
                cached_input_tokens: resp.usage.cache_read_input_tokens,
                cache_creation_input_tokens: resp.usage.cache_creation_input_tokens,
            }),
        }
    }

    async fn do_request(&self, body: Vec<u8>) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(body)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), timeout_ms = self.cfg.timeout_ms, "sending anthropic request");

        let resp = timeout(timeout_duration, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();
        let body = timeout(timeout_duration, crate::collect_body_limited(resp.into_body()))
            .await
            .map_err(|_| ProviderError::Timeout)??;

        Ok((status, body))
    }

    fn parse_response(status: StatusCode, body: Bytes) -> Result<ChatResponse, ProviderError> {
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

        let anthropic_resp: AnthropicResponse = serde_json::from_slice(&body).map_err(|e| {
            ProviderError::Request(format!(
                "parse error: {} body: {}",
                e,
                String::from_utf8_lossy(&body)
            ))
        })?;

        Ok(Self::convert_response(anthropic_resp))
    }
}

#[async_trait::async_trait]
impl Provider for Anthropic {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let anthropic_req = Self::convert_request(req);
        let body = serde_json::to_vec(&anthropic_req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let (status, resp_body) = self.do_request(body).await?;
        Self::parse_response(status, resp_body)
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        let mut anthropic_req = Self::convert_request(req);
        anthropic_req.stream = Some(true);

        let body = serde_json::to_vec(&anthropic_req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;
        let request = self.build_request(body)?;

        let connect_timeout = Duration::from_secs(30);

        debug_!(uri = %self.endpoint(), "sending anthropic stream request");

        let resp = timeout(connect_timeout, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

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

        // Transform Anthropic SSE stream to OpenAI-compatible SSE format.
        // Track model name from message_start for use in subsequent chunks.
        let model = req.model.clone();
        let stream_model = Arc::new(std::sync::Mutex::new(model));

        let stream = resp.into_body().into_data_stream().map(move |result| {
            let stream_model = stream_model.clone();
            result
                .map(move |bytes| Self::convert_stream_chunk(bytes, &stream_model))
                .map_err(|e| ProviderError::Request(e.to_string()))
        });

        Ok(Box::pin(stream))
    }
}

impl Anthropic {
    /// Convert Anthropic SSE event to OpenAI-compatible SSE format.
    fn convert_stream_chunk(
        bytes: Bytes,
        stream_model: &Arc<std::sync::Mutex<String>>,
    ) -> Bytes {
        let text = String::from_utf8_lossy(&bytes);
        let mut output = String::new();

        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data: ") {
                if data == "[DONE]" {
                    output.push_str("data: [DONE]\n\n");
                    continue;
                }

                if let Ok(event) = serde_json::from_str::<AnthropicStreamEvent>(data) {
                    // Extract model name from message_start for reuse in all chunks
                    if event.event_type == "message_start" {
                        if let Some(ref msg) = event.message {
                            if let Some(ref model) = msg.model {
                                if let Ok(mut m) = stream_model.lock() {
                                    *m = model.clone();
                                }
                            }
                        }
                    }

                    let model = stream_model.lock().map(|m| m.clone()).unwrap_or_default();
                    if let Some(openai_chunk) = Self::convert_event_to_openai(&event, &model) {
                        if let Ok(json) = serde_json::to_string(&openai_chunk) {
                            output.push_str("data: ");
                            output.push_str(&json);
                            output.push_str("\n\n");
                        }
                    }
                }
            } else if !line.is_empty() && !line.starts_with("event:") {
                output.push_str(line);
                output.push('\n');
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

    fn convert_event_to_openai(event: &AnthropicStreamEvent, model: &str) -> Option<OpenAIStreamChunk> {
        match event.event_type.as_str() {
            "content_block_delta" => {
                let delta = event.delta.as_ref()?;
                let text = delta.text.as_ref()?;

                Some(OpenAIStreamChunk {
                    id: "chatcmpl-stream".to_string(),
                    object: "chat.completion.chunk".to_string(),
                    created: Self::now_epoch(),
                    model: model.to_string(),
                    choices: vec![OpenAIStreamChoice {
                        index: 0,
                        delta: OpenAIDelta {
                            role: None,
                            content: Some(text.clone()),
                        },
                        finish_reason: None,
                    }],
                    usage: None,
                })
            }
            "message_start" => {
                Some(OpenAIStreamChunk {
                    id: "chatcmpl-stream".to_string(),
                    object: "chat.completion.chunk".to_string(),
                    created: Self::now_epoch(),
                    model: model.to_string(),
                    choices: vec![OpenAIStreamChoice {
                        index: 0,
                        delta: OpenAIDelta {
                            role: Some("assistant".to_string()),
                            content: None,
                        },
                        finish_reason: None,
                    }],
                    usage: None,
                })
            }
            "message_delta" => {
                // Anthropic sends usage in message_delta (final event before message_stop)
                let usage = event.usage.as_ref().map(|u| {
                    let input = u.input_tokens.unwrap_or(0);
                    let output = u.output_tokens.unwrap_or(0);
                    OpenAIStreamUsage {
                        prompt_tokens: input,
                        completion_tokens: output,
                        total_tokens: input + output,
                    }
                });

                Some(OpenAIStreamChunk {
                    id: "chatcmpl-stream".to_string(),
                    object: "chat.completion.chunk".to_string(),
                    created: Self::now_epoch(),
                    model: model.to_string(),
                    choices: vec![OpenAIStreamChoice {
                        index: 0,
                        delta: OpenAIDelta {
                            role: None,
                            content: None,
                        },
                        finish_reason: None,
                    }],
                    usage,
                })
            }
            "message_stop" => Some(OpenAIStreamChunk {
                id: "chatcmpl-stream".to_string(),
                object: "chat.completion.chunk".to_string(),
                created: Self::now_epoch(),
                model: model.to_string(),
                choices: vec![OpenAIStreamChoice {
                    index: 0,
                    delta: OpenAIDelta {
                        role: None,
                        content: None,
                    },
                    finish_reason: Some("stop".to_string()),
                }],
                usage: None,
            }),
            _ => None,
        }
    }
}

// Anthropic API types

#[derive(Debug, Serialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<AnthropicMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
}

#[derive(Debug, Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    id: String,
    model: String,
    content: Vec<ContentBlock>,
    stop_reason: Option<String>,
    usage: AnthropicUsage,
}

#[derive(Debug, Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    content_type: String,
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
struct AnthropicUsage {
    input_tokens: u32,
    output_tokens: u32,
    /// Tokens read from Anthropic's prompt cache
    #[serde(default)]
    cache_read_input_tokens: Option<u32>,
    /// Tokens written to Anthropic's prompt cache
    #[serde(default)]
    cache_creation_input_tokens: Option<u32>,
}

// Anthropic streaming types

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

#[derive(Debug, Deserialize)]
struct StreamDelta {
    #[serde(rename = "type")]
    #[allow(dead_code)]
    delta_type: Option<String>,
    text: Option<String>,
}

// OpenAI streaming types (for conversion)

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
}
