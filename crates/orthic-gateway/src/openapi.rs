//! OpenAPI documentation for Orthic Gateway.
//!
//! Provides OpenAPI 3.1 specification at `/api-docs/openapi.json`.
//!
//! # Feature Flag
//!
//! This module requires the `openapi` feature:
//!
//! ```toml
//! orthic-gateway = { version = "0.1", features = ["openapi"] }
//! ```

use serde::{Deserialize, Serialize};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi, ToSchema};

// ============================================================
// Request/Response Schemas
// ============================================================

/// Health check response.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "status": "ok",
    "version": "0.1.0"
}))]
pub struct HealthResponse {
    /// Service status (always "ok" when healthy).
    pub status: String,
    /// Service version (e.g., "0.1.0").
    pub version: String,
}

/// Chat message in a conversation.
///
/// Messages represent the conversation history between user and assistant.
/// Each message has a role and content.
///
/// ## Roles
///
/// | Role | Description | Example |
/// |------|-------------|---------|
/// | `system` | Sets the AI's behavior/persona. Optional, usually first message. | "You are a helpful coding assistant." |
/// | `user` | Messages from the human user. | "How do I read a file in Python?" |
/// | `assistant` | Previous AI responses (for multi-turn conversations). | "You can use the open() function..." |
///
/// ## Example Messages
///
/// **System message (sets behavior):**
/// ```json
/// {"role": "system", "content": "You are a helpful math tutor. Explain step by step."}
/// ```
///
/// **User message:**
/// ```json
/// {"role": "user", "content": "What is 2+2?"}
/// ```
///
/// **Assistant message (previous response):**
/// ```json
/// {"role": "assistant", "content": "2+2 equals 4."}
/// ```
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[schema(example = json!({
    "role": "user",
    "content": "How do I read a file in Python?"
}))]
pub struct ChatMessage {
    /// The role of the message author.
    ///
    /// Valid values:
    /// - `system` - Sets the AI's behavior (optional, first message only)
    /// - `user` - Human user's message
    /// - `assistant` - AI's previous response
    #[schema(example = "user")]
    pub role: String,
    /// The content of the message (supports markdown).
    #[schema(example = "How do I read a file in Python?")]
    pub content: String,
}

/// Chat completion request (OpenAI-compatible).
///
/// This is the main request format for generating AI responses.
/// The API is fully compatible with OpenAI's Chat Completions API.
///
/// ## Quick Start (curl)
///
/// ```bash
/// curl -X POST http://localhost:8080/v1/chat/completions \
///   -H "Authorization: Bearer sk-air-your-api-key" \
///   -H "Content-Type: application/json" \
///   -d '{
///     "model": "ep_xxxx",
///     "messages": [{"role": "user", "content": "Hello!"}]
///   }'
/// ```
///
/// ## Request Examples
///
/// ### 1. Simple Chat (minimal request)
/// ```json
/// {
///   "model": "ep_abc123",
///   "messages": [
///     {"role": "user", "content": "What is 2+2?"}
///   ]
/// }
/// ```
///
/// ### 2. With System Prompt (customize AI behavior)
/// ```json
/// {
///   "model": "ep_abc123",
///   "messages": [
///     {"role": "system", "content": "You are a helpful math tutor. Explain step by step."},
///     {"role": "user", "content": "Solve: 3x + 5 = 20"}
///   ],
///   "max_tokens": 500,
///   "temperature": 0.7
/// }
/// ```
///
/// ### 3. Multi-turn Conversation (with history)
/// ```json
/// {
///   "model": "ep_abc123",
///   "messages": [
///     {"role": "system", "content": "You are a helpful assistant."},
///     {"role": "user", "content": "My name is Alice"},
///     {"role": "assistant", "content": "Hello Alice! Nice to meet you."},
///     {"role": "user", "content": "What's my name?"}
///   ],
///   "max_tokens": 100
/// }
/// ```
///
/// ### 4. Streaming Response (real-time output)
/// ```json
/// {
///   "model": "ep_abc123",
///   "messages": [{"role": "user", "content": "Write a poem about coding"}],
///   "stream": true,
///   "max_tokens": 200
/// }
/// ```
///
/// ### 5. Code Generation (low temperature for precision)
/// ```json
/// {
///   "model": "ep_abc123",
///   "messages": [
///     {"role": "system", "content": "You are an expert programmer."},
///     {"role": "user", "content": "Write a Python fibonacci function"}
///   ],
///   "max_tokens": 1000,
///   "temperature": 0.2
/// }
/// ```
///
/// ### 6. Creative Writing (high temperature)
/// ```json
/// {
///   "model": "ep_abc123",
///   "messages": [{"role": "user", "content": "Write a creative story about a robot"}],
///   "max_tokens": 500,
///   "temperature": 1.2,
///   "top_p": 0.95
/// }
/// ```
///
/// ## JavaScript/TypeScript Example
///
/// ```javascript
/// const response = await fetch('http://localhost:8080/v1/chat/completions', {
///   method: 'POST',
///   headers: {
///     'Authorization': 'Bearer sk-air-your-api-key',
///     'Content-Type': 'application/json',
///   },
///   body: JSON.stringify({
///     model: 'ep_abc123',
///     messages: [
///       { role: 'system', content: 'You are a helpful assistant.' },
///       { role: 'user', content: 'Hello!' }
///     ],
///     max_tokens: 100
///   })
/// });
///
/// const data = await response.json();
/// console.log(data.choices[0].message.content);
/// ```
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[schema(example = json!({
    "model": "ep_abc123",
    "messages": [
        {"role": "system", "content": "You are a helpful assistant."},
        {"role": "user", "content": "What is the capital of France?"}
    ],
    "max_tokens": 100,
    "temperature": 0.7,
    "stream": false
}))]
pub struct ChatCompletionRequest {
    /// Model/endpoint identifier.
    ///
    /// Use the endpoint ID from orthic-console (e.g., "ep_abc123").
    /// Each endpoint is configured to route to a specific LLM provider.
    #[schema(example = "ep_abc123")]
    pub model: String,

    /// List of messages in the conversation.
    ///
    /// Order matters: system message (optional) → user/assistant pairs.
    ///
    /// Example for multi-turn:
    /// ```json
    /// [
    ///   {"role": "system", "content": "You are helpful."},
    ///   {"role": "user", "content": "Hi"},
    ///   {"role": "assistant", "content": "Hello!"},
    ///   {"role": "user", "content": "What's 2+2?"}
    /// ]
    /// ```
    pub messages: Vec<ChatMessage>,

    /// Maximum tokens to generate (default: model-specific).
    ///
    /// Controls response length. Common values:
    /// - `50-100`: Short answers (1-2 sentences)
    /// - `200-500`: Paragraphs
    /// - `1000-2000`: Long-form content
    /// - `4000+`: Very long outputs (articles, code files)
    #[serde(default)]
    #[schema(example = 500, minimum = 1, maximum = 128000)]
    pub max_tokens: Option<i32>,

    /// Sampling temperature (0.0 to 2.0, default: 1.0).
    ///
    /// Controls randomness/creativity:
    /// - `0.0`: Deterministic, always picks most likely token
    /// - `0.2-0.5`: Focused, coherent (best for code/facts)
    /// - `0.7-1.0`: Balanced (default)
    /// - `1.2-2.0`: Creative, more random (best for stories)
    #[serde(default)]
    #[schema(example = 0.7, minimum = 0.0, maximum = 2.0)]
    pub temperature: Option<f32>,

    /// Top-p (nucleus) sampling (0.0 to 1.0, default: 1.0).
    ///
    /// Alternative to temperature. Samples from tokens whose cumulative
    /// probability >= top_p.
    /// - `0.1`: Very focused (top 10% probability mass)
    /// - `0.5`: Moderate focus
    /// - `0.9`: More diverse (top 90% probability mass)
    /// - `1.0`: Consider all tokens (default)
    ///
    /// Tip: Use either temperature OR top_p, not both.
    #[serde(default)]
    #[schema(example = 0.9, minimum = 0.0, maximum = 1.0)]
    pub top_p: Option<f32>,

    /// Whether to stream the response (default: false).
    ///
    /// When `true`, returns Server-Sent Events (SSE) with partial responses.
    /// Text appears incrementally as it's generated - great for UX.
    ///
    /// SSE format:
    /// ```text
    /// data: {"id":"...","choices":[{"delta":{"content":"Hello"}}]}
    /// data: {"id":"...","choices":[{"delta":{"content":" world"}}]}
    /// data: [DONE]
    /// ```
    #[serde(default)]
    #[schema(example = false)]
    pub stream: Option<bool>,

    /// Stop sequences - generation stops when any of these appear.
    ///
    /// Useful for:
    /// - Code: `["```", "\n\n"]` - stop after code block
    /// - Q&A: `["Question:", "\n\n"]` - stop after answer
    /// - Lists: `["10.", "\n\n"]` - stop after 9 items
    #[serde(default)]
    #[schema(example = json!(["\n\n", "###"]))]
    pub stop: Option<Vec<String>>,
}

/// Token usage statistics.
///
/// Tracks how many tokens were used in the request and response.
/// Useful for monitoring costs (most APIs charge per token).
///
/// ## Token Estimation
///
/// Roughly: 1 token ≈ 4 characters or ¾ of a word in English.
///
/// | Text | Approx Tokens |
/// |------|---------------|
/// | "Hello world" | 2 |
/// | 100 words | 75-150 |
/// | 1 page (~500 words) | 375-750 |
/// | 1 code function | 50-200 |
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "prompt_tokens": 56,
    "completion_tokens": 128,
    "total_tokens": 184
}))]
pub struct UsageInfo {
    /// Number of tokens in the prompt (your messages).
    #[schema(example = 56)]
    pub prompt_tokens: i32,
    /// Number of tokens in the completion (AI response).
    #[schema(example = 128)]
    pub completion_tokens: i32,
    /// Total tokens used (prompt + completion). This is billed.
    #[schema(example = 184)]
    pub total_tokens: i32,
}

/// A single chat completion choice.
///
/// Most responses have one choice, but some models support
/// generating multiple alternatives (n > 1).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "index": 0,
    "message": {
        "role": "assistant",
        "content": "The capital of France is Paris."
    },
    "finish_reason": "stop"
}))]
pub struct ChatChoice {
    /// Index of this choice (0 for first/only choice).
    #[schema(example = 0)]
    pub index: i32,
    /// The generated message from the assistant.
    pub message: ChatMessage,
    /// Reason the generation stopped.
    ///
    /// | Value | Meaning |
    /// |-------|---------|
    /// | `stop` | Natural end or hit stop sequence |
    /// | `length` | Hit max_tokens limit (response may be cut off) |
    /// | `content_filter` | Blocked by safety filter |
    #[schema(example = "stop")]
    pub finish_reason: Option<String>,
}

/// Chat completion response (OpenAI-compatible).
///
/// This is the response format for non-streaming requests.
/// Contains the generated message(s) and usage statistics.
///
/// ## Response Examples
///
/// ### Simple Response
/// ```json
/// {
///   "id": "chatcmpl_abc123xyz",
///   "object": "chat.completion",
///   "created": 1703980800,
///   "model": "ep_abc123",
///   "choices": [{
///     "index": 0,
///     "message": {
///       "role": "assistant",
///       "content": "The answer is 4."
///     },
///     "finish_reason": "stop"
///   }],
///   "usage": {
///     "prompt_tokens": 12,
///     "completion_tokens": 5,
///     "total_tokens": 17
///   }
/// }
/// ```
///
/// ### Code Generation Response
/// ```json
/// {
///   "id": "chatcmpl_def456",
///   "object": "chat.completion",
///   "created": 1703980850,
///   "model": "ep_abc123",
///   "choices": [{
///     "index": 0,
///     "message": {
///       "role": "assistant",
///       "content": "Here's a fibonacci function:\n\n```python\ndef fib(n):\n    if n <= 1:\n        return n\n    return fib(n-1) + fib(n-2)\n```"
///     },
///     "finish_reason": "stop"
///   }],
///   "usage": {"prompt_tokens": 45, "completion_tokens": 89, "total_tokens": 134}
/// }
/// ```
///
/// ### Response Hit max_tokens (cut off)
/// ```json
/// {
///   "id": "chatcmpl_ghi789",
///   "choices": [{
///     "message": {"role": "assistant", "content": "Here's a guide:\n\n1. First..."},
///     "finish_reason": "length"  // <-- indicates cut off
///   }]
/// }
/// ```
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "id": "chatcmpl_abc123xyz",
    "object": "chat.completion",
    "created": 1703980800,
    "model": "ep_abc123",
    "choices": [{
        "index": 0,
        "message": {
            "role": "assistant",
            "content": "The capital of France is Paris. It's known as the 'City of Light' and is famous for the Eiffel Tower, the Louvre Museum, and its rich cultural heritage."
        },
        "finish_reason": "stop"
    }],
    "usage": {
        "prompt_tokens": 24,
        "completion_tokens": 42,
        "total_tokens": 66
    }
}))]
pub struct ChatCompletionResponse {
    /// Unique identifier for this completion (use for debugging/logging).
    #[schema(example = "chatcmpl_abc123xyz")]
    pub id: String,
    /// Object type (always "chat.completion" for non-streaming).
    #[schema(example = "chat.completion")]
    pub object: String,
    /// Unix timestamp when created (seconds since epoch).
    #[schema(example = 1703980800)]
    pub created: i64,
    /// Model/endpoint used for generation.
    #[schema(example = "ep_abc123")]
    pub model: String,
    /// List of completion choices (usually one).
    pub choices: Vec<ChatChoice>,
    /// Token usage statistics (for billing/monitoring).
    pub usage: Option<UsageInfo>,
}

/// Streaming chat completion chunk.
///
/// When `stream: true`, the response is sent as Server-Sent Events (SSE).
/// Each chunk contains a partial response that should be concatenated.
///
/// ## Streaming Response Format
///
/// ```text
/// data: {"id":"chatcmpl_xxx","object":"chat.completion.chunk","choices":[{"delta":{"role":"assistant"}}]}
///
/// data: {"id":"chatcmpl_xxx","object":"chat.completion.chunk","choices":[{"delta":{"content":"Hello"}}]}
///
/// data: {"id":"chatcmpl_xxx","object":"chat.completion.chunk","choices":[{"delta":{"content":"!"}}]}
///
/// data: {"id":"chatcmpl_xxx","object":"chat.completion.chunk","choices":[{"delta":{},"finish_reason":"stop"}]}
///
/// data: [DONE]
/// ```
///
/// ## Chunk Types
///
/// | Chunk | delta.role | delta.content | finish_reason |
/// |-------|------------|---------------|---------------|
/// | First | "assistant" | null | null |
/// | Middle (many) | null | "text..." | null |
/// | Final | null | null | "stop" |
///
/// ## JavaScript Example (Streaming)
///
/// ```javascript
/// const response = await fetch('/v1/chat/completions', {
///   method: 'POST',
///   headers: {
///     'Authorization': 'Bearer sk-air-xxx',
///     'Content-Type': 'application/json',
///   },
///   body: JSON.stringify({
///     model: 'ep_abc123',
///     messages: [{role: 'user', content: 'Hello'}],
///     stream: true
///   })
/// });
///
/// const reader = response.body.getReader();
/// const decoder = new TextDecoder();
/// let fullContent = '';
///
/// while (true) {
///   const {done, value} = await reader.read();
///   if (done) break;
///
///   const chunk = decoder.decode(value);
///   const lines = chunk.split('\n').filter(line => line.startsWith('data: '));
///
///   for (const line of lines) {
///     const data = line.slice(6); // Remove 'data: '
///     if (data === '[DONE]') continue;
///
///     const json = JSON.parse(data);
///     const content = json.choices[0]?.delta?.content || '';
///     fullContent += content;
///     // Update UI incrementally here
///     document.getElementById('output').textContent = fullContent;
///   }
/// }
/// ```
///
/// ## React Example (with state)
///
/// ```javascript
/// const [content, setContent] = useState('');
///
/// // In your stream handler:
/// const newContent = json.choices[0]?.delta?.content || '';
/// setContent(prev => prev + newContent);
/// ```
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "id": "chatcmpl_stream_abc123",
    "object": "chat.completion.chunk",
    "created": 1703980800,
    "model": "ep_abc123",
    "choices": [{
        "index": 0,
        "delta": {
            "content": "Hello"
        },
        "finish_reason": null
    }]
}))]
pub struct ChatCompletionChunk {
    /// Unique identifier (same across all chunks in a stream).
    #[schema(example = "chatcmpl_stream_abc123")]
    pub id: String,
    /// Object type (always "chat.completion.chunk" for streaming).
    #[schema(example = "chat.completion.chunk")]
    pub object: String,
    /// Unix timestamp when created.
    #[schema(example = 1703980800)]
    pub created: i64,
    /// Model/endpoint used for generation.
    #[schema(example = "ep_abc123")]
    pub model: String,
    /// List of delta choices (usually one).
    pub choices: Vec<ChatChunkChoice>,
}

/// A single streaming choice delta.
///
/// Contains incremental content as it's generated.
///
/// ## Delta Sequence
///
/// 1. **First chunk**: `{"delta": {"role": "assistant"}, "finish_reason": null}`
/// 2. **Content chunks**: `{"delta": {"content": "text"}, "finish_reason": null}`
/// 3. **Final chunk**: `{"delta": {}, "finish_reason": "stop"}`
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "index": 0,
    "delta": {
        "content": " world"
    },
    "finish_reason": null
}))]
pub struct ChatChunkChoice {
    /// Index of this choice (0 for first/only choice).
    #[schema(example = 0)]
    pub index: i32,
    /// The delta (incremental) content.
    pub delta: ChatDelta,
    /// Reason the generation stopped (only in final chunk).
    ///
    /// Values: `"stop"`, `"length"`, `"content_filter"`, or `null`
    #[schema(example = json!(null))]
    pub finish_reason: Option<String>,
}

/// Delta content in a streaming response.
///
/// Each delta contains a small piece of the response:
///
/// | Chunk | Example Delta |
/// |-------|---------------|
/// | First | `{"role": "assistant"}` |
/// | Middle | `{"content": "Hello"}` |
/// | Middle | `{"content": " world"}` |
/// | Final | `{}` (empty) |
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "content": "Hello"
}))]
pub struct ChatDelta {
    /// The role (only present in first chunk).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "assistant")]
    pub role: Option<String>,
    /// The content delta (incremental text, present in middle chunks).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "Hello")]
    pub content: Option<String>,
}

/// Error response.
///
/// All errors follow the OpenAI error format.
///
/// ## Error Examples
///
/// ### Authentication Error (401)
/// ```json
/// {
///   "error": {
///     "message": "Invalid or missing API key",
///     "type": "authentication_error",
///     "code": "invalid_api_key"
///   }
/// }
/// ```
///
/// ### Rate Limit Error (429)
/// ```json
/// {
///   "error": {
///     "message": "Rate limit exceeded. Please retry after 60 seconds.",
///     "type": "rate_limit_error",
///     "code": "rate_limit_exceeded"
///   }
/// }
/// ```
///
/// ### Quota Exceeded (429)
/// ```json
/// {
///   "error": {
///     "message": "Monthly token quota exceeded",
///     "type": "rate_limit_error",
///     "code": "quota_exceeded"
///   }
/// }
/// ```
///
/// ### Server Error (500)
/// ```json
/// {
///   "error": {
///     "message": "An internal error occurred",
///     "type": "server_error",
///     "code": "internal_error"
///   }
/// }
/// ```
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "error": {
        "message": "Invalid or missing API key",
        "type": "authentication_error",
        "code": "invalid_api_key"
    }
}))]
pub struct ErrorResponse {
    /// Error details.
    pub error: ErrorDetail,
}

/// Error details.
///
/// | Type | Common Codes | HTTP Status |
/// |------|--------------|-------------|
/// | `authentication_error` | `invalid_api_key`, `expired_api_key` | 401 |
/// | `rate_limit_error` | `rate_limit_exceeded`, `quota_exceeded` | 429 |
/// | `invalid_request_error` | `invalid_model`, `missing_field` | 400 |
/// | `server_error` | `internal_error`, `provider_error` | 500 |
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "message": "Invalid or missing API key",
    "type": "authentication_error",
    "code": "invalid_api_key"
}))]
pub struct ErrorDetail {
    /// Human-readable error message.
    #[schema(example = "Invalid or missing API key")]
    pub message: String,
    /// Error type category.
    #[serde(rename = "type")]
    #[schema(example = "authentication_error")]
    pub error_type: String,
    /// Specific error code (for programmatic handling).
    #[schema(example = "invalid_api_key")]
    pub code: Option<String>,
}

// ============================================================
// Models Endpoint Schemas
// ============================================================

/// Model object (OpenAI-compatible).
///
/// Represents an available model (endpoint) that can be used for chat completions.
/// The `id` field is the endpoint ID to use in the `model` field of chat requests.
///
/// ## Example
///
/// ```json
/// {
///   "id": "ep_abc123",
///   "object": "model",
///   "created": 1703980800,
///   "owned_by": "org_xyz789"
/// }
/// ```
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "id": "ep_abc123",
    "object": "model",
    "created": 1703980800,
    "owned_by": "org_xyz789"
}))]
pub struct ModelObject {
    /// Model/endpoint ID. Use this value in the `model` field of chat requests.
    #[schema(example = "ep_abc123")]
    pub id: String,
    /// Object type (always "model").
    #[schema(example = "model")]
    pub object: String,
    /// Unix timestamp when the endpoint was created.
    #[schema(example = 1703980800)]
    pub created: i64,
    /// Organization or owner ID that owns this endpoint.
    #[schema(example = "org_xyz789")]
    pub owned_by: String,
}

/// Model list response (OpenAI-compatible).
///
/// Returns a list of available models (endpoints) for the authenticated API key.
///
/// ## Response Example
///
/// ```json
/// {
///   "object": "list",
///   "data": [
///     {"id": "ep_gpt4", "object": "model", "created": 1703980800, "owned_by": "org_xyz"},
///     {"id": "ep_claude", "object": "model", "created": 1703980900, "owned_by": "org_xyz"}
///   ]
/// }
/// ```
///
/// ## JavaScript Example
///
/// ```javascript
/// const response = await fetch('http://localhost:8080/v1/models', {
///   headers: {
///     'Authorization': 'Bearer sk-air-your-api-key'
///   }
/// });
///
/// const { data } = await response.json();
/// console.log('Available models:', data.map(m => m.id));
/// // Output: ['ep_gpt4', 'ep_claude', ...]
/// ```
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(example = json!({
    "object": "list",
    "data": [
        {"id": "ep_gpt4", "object": "model", "created": 1703980800, "owned_by": "org_xyz789"},
        {"id": "ep_claude", "object": "model", "created": 1703980900, "owned_by": "org_xyz789"}
    ]
}))]
pub struct ModelListResponse {
    /// Object type (always "list").
    #[schema(example = "list")]
    pub object: String,
    /// List of available models.
    pub data: Vec<ModelObject>,
}

// ============================================================
// Security Scheme
// ============================================================

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .description(Some("API key from orthic-console (starts with sk-air-)"))
                        .build(),
                ),
            );
        }
    }
}

// ============================================================
// OpenAPI Specification
// ============================================================

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Orthic Gateway API",
        version = "0.1.0",
        description = r#"OpenAI-compatible LLM proxy gateway with authentication, quota enforcement, and usage tracking.

## Quick Start

```bash
curl -X POST http://localhost:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-air-your-api-key" \
  -H "Content-Type: application/json" \
  -d '{"model": "ep_xxxx", "messages": [{"role": "user", "content": "Hello!"}]}'
```

## Authentication

All requests require a Bearer token (API key) in the Authorization header:
```
Authorization: Bearer sk-air-xxxx
```

API keys are managed via orthic-console.

## Model Mapping

The `model` field in requests maps to endpoint IDs (e.g., `ep_xxxx`) configured in orthic-console. Each endpoint routes to a specific LLM provider (OpenAI, Anthropic, DeepSeek, etc.).

## Rate Limits

Rate limits are enforced per API key:
- RPM (Requests per Minute)
- TPM (Tokens per Minute)
- RPD (Requests per Day)
- TPD (Tokens per Day)

When exceeded, you'll receive a 429 error with details.

## Streaming

Set `"stream": true` for real-time responses. The response will be Server-Sent Events (SSE) format."#,
        contact(
            name = "Orthic Team",
            email = "support@orthic.io"
        ),
        license(
            name = "MIT OR Apache-2.0"
        )
    ),
    servers(
        (url = "http://localhost:8080", description = "Local development"),
        (url = "https://gateway.orthic.io", description = "Production")
    ),
    tags(
        (name = "health", description = "Health check endpoints"),
        (name = "chat", description = "Chat completion endpoints (OpenAI-compatible)"),
        (name = "models", description = "Model listing endpoints (OpenAI-compatible)")
    ),
    paths(
        health,
        chat_completions,
        list_models,
    ),
    components(
        schemas(
            HealthResponse,
            ChatMessage,
            ChatCompletionRequest,
            ChatCompletionResponse,
            ChatChoice,
            UsageInfo,
            ChatCompletionChunk,
            ChatChunkChoice,
            ChatDelta,
            ErrorResponse,
            ErrorDetail,
            ModelObject,
            ModelListResponse,
        )
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

/// Health check endpoint.
///
/// Returns service status and version. Use for liveness/readiness probes.
#[utoipa::path(
    get,
    path = "/health",
    tag = "health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse,
            example = json!({"status": "ok", "version": "0.1.0"})
        )
    )
)]
#[allow(dead_code)]
fn health() {}

/// Create a chat completion.
///
/// Sends messages to an LLM endpoint and receives a completion response.
/// Supports both streaming and non-streaming modes.
///
/// ## Non-Streaming Example
///
/// ```bash
/// curl -X POST http://localhost:8080/v1/chat/completions \
///   -H "Authorization: Bearer sk-air-xxx" \
///   -H "Content-Type: application/json" \
///   -d '{
///     "model": "ep_abc123",
///     "messages": [
///       {"role": "user", "content": "Hello!"}
///     ]
///   }'
/// ```
///
/// ## Streaming Example
///
/// ```bash
/// curl -X POST http://localhost:8080/v1/chat/completions \
///   -H "Authorization: Bearer sk-air-xxx" \
///   -H "Content-Type: application/json" \
///   -d '{
///     "model": "ep_abc123",
///     "messages": [{"role": "user", "content": "Hello!"}],
///     "stream": true
///   }'
/// ```
#[utoipa::path(
    post,
    path = "/v1/chat/completions",
    tag = "chat",
    request_body(
        content = ChatCompletionRequest,
        description = "Chat completion request",
        content_type = "application/json",
        example = json!({
            "model": "ep_abc123",
            "messages": [
                {"role": "system", "content": "You are a helpful assistant."},
                {"role": "user", "content": "What is the capital of France?"}
            ],
            "max_tokens": 100,
            "temperature": 0.7
        })
    ),
    responses(
        (status = 200, description = "Chat completion response", body = ChatCompletionResponse,
            headers(
                ("X-Log-Id" = String, description = "Request trace ID for debugging"),
                ("X-Request-Id" = String, description = "Unique request identifier")
            ),
            example = json!({
                "id": "chatcmpl_abc123",
                "object": "chat.completion",
                "created": 1703980800,
                "model": "ep_abc123",
                "choices": [{
                    "index": 0,
                    "message": {"role": "assistant", "content": "The capital of France is Paris."},
                    "finish_reason": "stop"
                }],
                "usage": {"prompt_tokens": 24, "completion_tokens": 8, "total_tokens": 32}
            })
        ),
        (status = 401, description = "Invalid or missing API key", body = ErrorResponse,
            example = json!({
                "error": {"message": "Invalid API key", "type": "authentication_error", "code": "invalid_api_key"}
            })
        ),
        (status = 429, description = "Rate limit or quota exceeded", body = ErrorResponse,
            example = json!({
                "error": {"message": "Rate limit exceeded", "type": "rate_limit_error", "code": "rate_limit_exceeded"}
            })
        ),
        (status = 500, description = "Internal server error", body = ErrorResponse,
            example = json!({
                "error": {"message": "Internal error", "type": "server_error", "code": "internal_error"}
            })
        )
    ),
    security(
        ("bearer_auth" = [])
    )
)]
#[allow(dead_code)]
fn chat_completions() {}

/// List available models.
///
/// Returns a list of models (endpoints) available to the authenticated API key.
/// This is useful for discovering which endpoints you can use.
///
/// ## Example
///
/// ```bash
/// curl http://localhost:8080/v1/models \
///   -H "Authorization: Bearer sk-air-xxx"
/// ```
///
/// ## JavaScript Example
///
/// ```javascript
/// const response = await fetch('http://localhost:8080/v1/models', {
///   headers: {
///     'Authorization': 'Bearer sk-air-your-api-key'
///   }
/// });
///
/// const { data } = await response.json();
/// console.log('Available models:', data.map(m => m.id));
/// // Output: ['ep_gpt4', 'ep_claude', ...]
///
/// // Use one of the models for chat
/// const chatResponse = await fetch('http://localhost:8080/v1/chat/completions', {
///   method: 'POST',
///   headers: {
///     'Authorization': 'Bearer sk-air-your-api-key',
///     'Content-Type': 'application/json',
///   },
///   body: JSON.stringify({
///     model: data[0].id,  // Use first available model
///     messages: [{role: 'user', content: 'Hello!'}]
///   })
/// });
/// ```
#[utoipa::path(
    get,
    path = "/v1/models",
    tag = "models",
    responses(
        (status = 200, description = "List of available models", body = ModelListResponse,
            headers(
                ("X-Log-Id" = String, description = "Request trace ID for debugging")
            ),
            example = json!({
                "object": "list",
                "data": [
                    {"id": "ep_gpt4", "object": "model", "created": 1703980800, "owned_by": "org_xyz789"},
                    {"id": "ep_claude", "object": "model", "created": 1703980900, "owned_by": "org_xyz789"},
                    {"id": "ep_deepseek", "object": "model", "created": 1703981000, "owned_by": "org_xyz789"}
                ]
            })
        ),
        (status = 401, description = "Invalid or missing API key", body = ErrorResponse,
            example = json!({
                "error": {"message": "Invalid API key", "type": "invalid_request_error", "code": "invalid_api_key"}
            })
        ),
        (status = 500, description = "Internal server error", body = ErrorResponse,
            example = json!({
                "error": {"message": "Failed to list models", "type": "server_error"}
            })
        )
    ),
    security(
        ("bearer_auth" = [])
    )
)]
#[allow(dead_code)]
fn list_models() {}

/// Get the OpenAPI JSON specification.
pub fn openapi_json() -> String {
    ApiDoc::openapi()
        .to_json()
        .unwrap_or_else(|_| "{}".to_string())
}

/// Get the Swagger UI HTML page.
///
/// This returns a simple HTML page that loads Swagger UI from CDN
/// and points to the local OpenAPI spec.
pub fn swagger_ui_html() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Orthic Gateway - API Documentation</title>
    <link rel="stylesheet" type="text/css" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css" />
    <style>
        html { box-sizing: border-box; overflow: -moz-scrollbars-vertical; overflow-y: scroll; }
        *, *:before, *:after { box-sizing: inherit; }
        body { margin: 0; background: #fafafa; }
    </style>
</head>
<body>
    <div id="swagger-ui"></div>
    <script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js" charset="UTF-8"></script>
    <script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-standalone-preset.js" charset="UTF-8"></script>
    <script>
        window.onload = function() {
            window.ui = SwaggerUIBundle({
                url: "/api-docs/openapi.json",
                dom_id: '#swagger-ui',
                deepLinking: true,
                presets: [
                    SwaggerUIBundle.presets.apis,
                    SwaggerUIStandalonePreset
                ],
                plugins: [
                    SwaggerUIBundle.plugins.DownloadUrl
                ],
                layout: "StandaloneLayout"
            });
        };
    </script>
</body>
</html>"#.to_string()
}
