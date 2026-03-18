//! Orthic Universal Protocol types.
//!
//! Defines the superset protocol that losslessly maps all five LLM protocol families:
//! OpenAI Chat Completions, OpenAI Responses API, Anthropic Messages,
//! Google Gemini, and Orthic Native.

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Conversion policy
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Content block conversion policy — controls behavior when blocks
/// cannot be represented in the target wire format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversionPolicy {
    /// Error if any block cannot be converted (400).
    Strict,
    /// Convert what's possible, report drops via header (default).
    #[default]
    Graceful,
    /// Drop silently (legacy behavior, explicit opt-in).
    Silent,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// ContentBlock — the core building block
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Orthic superset ContentBlock — strict superset of all five protocol families.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    // ── Basic content ──
    /// Text content — supported by all protocol families.
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cache_control: Option<CacheControl>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        annotations: Option<Vec<Annotation>>,
    },

    /// Thinking / reasoning process.
    /// Sources: Anthropic ThinkingBlock, Gemini thought Part,
    ///          DeepSeek/Kimi/Qwen reasoning_content,
    ///          Responses API reasoning Item.
    Thinking {
        thinking: String,
        /// Anthropic signature (for multi-turn round-trip).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
        /// Responses API reasoning summary.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        summary: Option<String>,
        /// Whether reasoning tokens are encrypted/invisible (OpenAI o-series).
        #[serde(default)]
        redacted: bool,
    },

    // ── Tool calls ──
    /// Tool call request (model → client).
    /// Unifies: OpenAI tool_calls, Responses function_call Item,
    ///          Anthropic ToolUseBlock, Gemini FunctionCall Part.
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },

    /// Tool execution result (client → model).
    /// Unifies: OpenAI {role:"tool"}, Responses function_call_output Item,
    ///          Anthropic ToolResultBlock, Gemini FunctionResponse Part.
    ToolResult {
        tool_use_id: String,
        content: Vec<ToolResultContent>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        is_error: Option<bool>,
    },

    // ── Built-in tool results (Responses API concepts) ──
    /// Web search call and results.
    WebSearchCall {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        query: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        results: Option<Vec<WebSearchResult>>,
        status: BuiltinToolStatus,
    },

    /// File search call and results.
    FileSearchCall {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        queries: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        results: Option<Vec<FileSearchResult>>,
        status: BuiltinToolStatus,
    },

    /// Code execution call and results.
    CodeExecution {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        status: BuiltinToolStatus,
    },

    /// MCP tool call.
    McpCall {
        id: String,
        server_label: String,
        tool_name: String,
        arguments: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<Value>,
        status: BuiltinToolStatus,
    },

    // ── Multimodal ──
    Image {
        source: ImageSource,
    },

    Document {
        source: DocumentSource,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        media_type: Option<String>,
    },

    Audio {
        source: AudioSource,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },

    // ── Catch-all ──
    /// Provider-specific opaque content, round-tripped as-is.
    Raw {
        provider: String,
        raw_type: String,
        data: Value,
    },
}

impl ContentBlock {
    /// Human-readable type name for diagnostics and ConversionReport.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Text { .. } => "text",
            Self::Thinking { .. } => "thinking",
            Self::ToolUse { .. } => "tool_use",
            Self::ToolResult { .. } => "tool_result",
            Self::Image { .. } => "image",
            Self::Document { .. } => "document",
            Self::Audio { .. } => "audio",
            Self::WebSearchCall { .. } => "web_search_call",
            Self::FileSearchCall { .. } => "file_search_call",
            Self::CodeExecution { .. } => "code_execution",
            Self::McpCall { .. } => "mcp_call",
            Self::Raw { .. } => "raw",
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Supporting types for ContentBlock
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Cache control marker (Anthropic-originated, useful for all providers).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheControl {
    #[serde(rename = "type")]
    pub control_type: String,
}

impl CacheControl {
    pub fn ephemeral() -> Self {
        Self {
            control_type: "ephemeral".into(),
        }
    }
}

/// Annotation on text content (URL citations, file citations).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Annotation {
    UrlCitation {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        start_index: usize,
        end_index: usize,
    },
    FileCitation {
        file_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
    },
}

/// Content inside a ToolResult.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolResultContent {
    Text { text: String },
    Image { source: ImageSource },
}

/// Built-in tool execution status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinToolStatus {
    InProgress,
    Completed,
    Failed,
}

/// Web search result entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

/// File search result entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSearchResult {
    pub file_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Media source types
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ImageSource {
    Base64 {
        data: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        media_type: Option<String>,
    },
    Url {
        url: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DocumentSource {
    Base64 {
        data: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        media_type: Option<String>,
    },
    Url {
        url: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudioSource {
    Base64 {
        data: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        media_type: Option<String>,
    },
    Url {
        url: String,
    },
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Role
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Message role.
///
/// `Tool` is accepted on inbound OpenAI requests (role: "tool") and
/// converted to a `User` message with a `ToolResult` ContentBlock internally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    /// OpenAI tool-result role. Normalized to User + ToolResult on parse.
    Tool,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// UniversalMessage
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Orthic unified message.
///
/// The `content` field accepts both a plain string and a ContentBlock array
/// via custom deserialization. A plain `"hello"` is auto-wrapped into
/// `vec![ContentBlock::Text { text: "hello", .. }]`.
#[derive(Debug, Clone, Serialize)]
pub struct UniversalMessage {
    pub role: Role,
    #[serde(serialize_with = "serialize_content")]
    pub content: Vec<ContentBlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Arbitrary metadata attached to this message (Responses API items, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

impl UniversalMessage {
    /// Create a simple text message.
    pub fn text(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: vec![ContentBlock::Text {
                text: content.into(),
                cache_control: None,
                annotations: None,
            }],
            name: None,
            metadata: None,
        }
    }

    /// Create a message from multiple content blocks.
    pub fn with_blocks(role: Role, blocks: Vec<ContentBlock>) -> Self {
        Self {
            role,
            content: blocks,
            name: None,
            metadata: None,
        }
    }

    /// Extract concatenated text content (all Text blocks joined).
    /// Used by: InjectionHandler, GuardrailHandler, Tokenizer, CacheHandler.
    pub fn text_content(&self) -> String {
        self.content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }

    /// Iterate over text parts without allocation.
    pub fn text_parts(&self) -> impl Iterator<Item = &str> {
        self.content.iter().filter_map(|b| match b {
            ContentBlock::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }

    /// Check if message has only text content.
    pub fn is_text_only(&self) -> bool {
        self.content
            .iter()
            .all(|b| matches!(b, ContentBlock::Text { .. }))
    }
}

// Custom serde for UniversalMessage: accept "hello" or [{"type":"text","text":"hello"}],
// OpenAI `tool_calls` on assistant messages, and `role: "tool"` messages.
impl<'de> Deserialize<'de> for UniversalMessage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        /// OpenAI tool_call object on assistant messages.
        #[derive(Deserialize)]
        struct OpenAIToolCall {
            id: String,
            function: OpenAIFunction,
        }

        #[derive(Deserialize)]
        struct OpenAIFunction {
            name: String,
            #[serde(default)]
            arguments: String,
        }

        #[derive(Deserialize)]
        struct RawMessage {
            role: Role,
            #[serde(deserialize_with = "deserialize_content")]
            content: Vec<ContentBlock>,
            #[serde(default)]
            name: Option<String>,
            #[serde(default)]
            metadata: Option<Value>,
            /// OpenAI assistant messages carry tool_calls as a sibling of content.
            #[serde(default)]
            tool_calls: Option<Vec<OpenAIToolCall>>,
            /// OpenAI tool-result messages use tool_call_id.
            #[serde(default)]
            tool_call_id: Option<String>,
        }

        let raw = RawMessage::deserialize(deserializer)?;

        let mut content = raw.content;

        // Handle OpenAI `role: "tool"` → convert to User + ToolResult
        if raw.role == Role::Tool {
            let tool_use_id = raw.tool_call_id.unwrap_or_default();
            let text = content
                .iter()
                .filter_map(|b| match b {
                    ContentBlock::Text { text, .. } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("");
            return Ok(UniversalMessage {
                role: Role::User,
                content: vec![ContentBlock::ToolResult {
                    tool_use_id,
                    content: vec![ToolResultContent::Text { text }],
                    is_error: None,
                }],
                name: raw.name,
                metadata: raw.metadata,
            });
        }

        // Handle OpenAI assistant `tool_calls` → append ToolUse blocks
        if let Some(tool_calls) = raw.tool_calls {
            for tc in tool_calls {
                let input = serde_json::from_str(&tc.function.arguments)
                    .unwrap_or(Value::Object(Default::default()));
                content.push(ContentBlock::ToolUse {
                    id: tc.id,
                    name: tc.function.name,
                    input,
                });
            }
        }

        Ok(UniversalMessage {
            role: raw.role,
            content,
            name: raw.name,
            metadata: raw.metadata,
        })
    }
}

/// Deserialize content field: accepts both String and Vec<ContentBlock>.
///
/// Also handles OpenAI's `image_url` type by converting to `Image` with `Url` source.
fn deserialize_content<'de, D>(deserializer: D) -> Result<Vec<ContentBlock>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de;

    struct ContentVisitor;

    impl<'de> de::Visitor<'de> for ContentVisitor {
        type Value = Vec<ContentBlock>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a string or array of content blocks")
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            Ok(vec![ContentBlock::Text {
                text: v.to_owned(),
                cache_control: None,
                annotations: None,
            }])
        }

        fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            Ok(vec![ContentBlock::Text {
                text: v,
                cache_control: None,
                annotations: None,
            }])
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: de::SeqAccess<'de>,
        {
            // Deserialize each element as raw Value first, then convert.
            // This handles OpenAI `image_url` blocks that don't match our tagged enum.
            let mut blocks = Vec::new();
            while let Some(val) = seq.next_element::<Value>()? {
                match convert_content_block(val) {
                    Ok(block) => blocks.push(block),
                    Err(e) => return Err(de::Error::custom(e)),
                }
            }
            Ok(blocks)
        }

        fn visit_none<E>(self) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            Ok(vec![])
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            Ok(vec![])
        }
    }

    deserializer.deserialize_any(ContentVisitor)
}

/// Convert a raw JSON Value to ContentBlock, handling OpenAI-specific types.
///
/// Maps `image_url` → `Image { source: Url { .. } }` before standard deserialization.
fn convert_content_block(mut val: Value) -> Result<ContentBlock, String> {
    if let Some(obj) = val.as_object_mut() {
        if obj.get("type").and_then(|t| t.as_str()) == Some("image_url") {
            // OpenAI format: {"type": "image_url", "image_url": {"url": "...", "detail": "..."}}
            if let Some(image_url_obj) = obj.remove("image_url") {
                let url = image_url_obj
                    .get("url")
                    .and_then(|u| u.as_str())
                    .unwrap_or("")
                    .to_string();
                return Ok(ContentBlock::Image {
                    source: ImageSource::Url { url },
                });
            }
        }
    }
    // Standard deserialization for all other types
    serde_json::from_value(val).map_err(|e| e.to_string())
}

/// Serialize content: single text block → string, otherwise array.
fn serialize_content<S>(content: &[ContentBlock], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    // Single text-only block → serialize as plain string for OpenAI compat
    if content.len() == 1 {
        if let ContentBlock::Text {
            text,
            cache_control: None,
            annotations: None,
        } = &content[0]
        {
            return serializer.serialize_str(text);
        }
    }
    content.serialize(serializer)
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// UniversalRequest
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Unified request — replaces ChatRequest.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UniversalRequest {
    pub model: String,
    pub messages: Vec<UniversalMessage>,

    /// System instruction (top-level).
    /// Maps to: Anthropic `system`, Responses `instructions`, Gemini `systemInstruction`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Vec<ContentBlock>>,

    // ── State management ──
    /// Reference previous response for stateful conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,

    /// Session ID for Orthic Agent Service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,

    /// Whether to persist this interaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,

    // ── Tools ──
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolDefinition>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,

    // ── Generation parameters ──
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,

    #[serde(default)]
    pub stream: bool,

    /// Stream options for controlling streaming behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<StreamOptions>,

    // ── Response format control ──
    /// Response format constraint (JSON mode, JSON schema).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_format: Option<ResponseFormatSpec>,

    /// Seed for deterministic sampling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,

    // ── Thinking control ──
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingConfig>,

    // ── End-user tracking ──
    /// End-user identifier for per-user analytics.
    /// Maps from OpenAI `user` field or `X-Orthic-User` header.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,

    // ── Provider pass-through ──
    /// Arbitrary provider-specific parameters forwarded as-is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_params: Option<Value>,
}

/// Stream options for controlling streaming behavior.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamOptions {
    /// Include usage statistics in the final streaming chunk.
    #[serde(default)]
    pub include_usage: bool,
}

/// Response format constraint.
///
/// Accepts both the internal flat form and OpenAI's nested form:
/// - Flat:   `{"type": "json_schema", "name": "foo", "schema": {...}}`
/// - Nested: `{"type": "json_schema", "json_schema": {"name": "foo", "schema": {...}}}`
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResponseFormatSpec {
    /// No constraint (default text output).
    Text,
    /// JSON mode — model outputs valid JSON.
    JsonObject,
    /// JSON Schema — model outputs JSON matching a schema.
    JsonSchema {
        name: String,
        schema: Value,
        #[serde(default)]
        strict: bool,
    },
}

impl<'de> Deserialize<'de> for ResponseFormatSpec {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let rf_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("text");
        match rf_type {
            "text" => Ok(ResponseFormatSpec::Text),
            "json_object" => Ok(ResponseFormatSpec::JsonObject),
            "json_schema" => {
                // Accept OpenAI nested form: {"type":"json_schema","json_schema":{...}}
                let source = value
                    .get("json_schema")
                    .unwrap_or(&value);
                let name = source
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or_default()
                    .to_string();
                let schema = source
                    .get("schema")
                    .cloned()
                    .unwrap_or(Value::Object(Default::default()));
                let strict = source
                    .get("strict")
                    .and_then(|s| s.as_bool())
                    .unwrap_or(false);
                Ok(ResponseFormatSpec::JsonSchema {
                    name,
                    schema,
                    strict,
                })
            }
            other => Err(serde::de::Error::custom(format!(
                "unknown response_format type: \"{other}\". Supported: text, json_object, json_schema"
            ))),
        }
    }
}

/// Thinking/reasoning configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThinkingConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_tokens: Option<u32>,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Tool definitions
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Tool definition — extends Function tools with built-in tools and MCP.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolDefinition {
    /// Custom function tool.
    Function {
        name: String,
        description: String,
        parameters: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        strict: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cache_control: Option<CacheControl>,
    },
    /// Built-in web search.
    WebSearch {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        search_context_size: Option<String>,
    },
    /// Built-in file search.
    FileSearch { vector_store_ids: Vec<String> },
    /// Code interpreter.
    CodeInterpreter {},
    /// MCP server.
    Mcp {
        server_label: String,
        server_url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        require_approval: Option<String>,
    },
    /// Computer use.
    ComputerUse { environment: String },
}

/// Tool choice control.
///
/// Accepts either a string shorthand (`"auto"`, `"none"`, `"required"`)
/// or an object `{"type": "function", "name": "my_tool"}`.
///
/// Uses manual Deserialize to provide clear error messages instead of
/// serde's opaque `#[serde(untagged)]` errors.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ToolChoice {
    /// String shorthand: "auto", "none", "required".
    Mode(String),
    /// Specific tool by name.
    Named {
        #[serde(rename = "type")]
        choice_type: String,
        name: String,
    },
}

impl<'de> Deserialize<'de> for ToolChoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::String(s) => Ok(ToolChoice::Mode(s)),
            Value::Object(map) => {
                let choice_type = map
                    .get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("function")
                    .to_string();
                let name = map
                    .get("name")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        serde::de::Error::custom(
                            "tool_choice object requires a non-empty \"name\" field, e.g. {\"type\": \"function\", \"name\": \"my_tool\"}",
                        )
                    })?;
                if name.is_empty() {
                    return Err(serde::de::Error::custom(
                        "tool_choice \"name\" must not be empty",
                    ));
                }
                Ok(ToolChoice::Named {
                    choice_type,
                    name: name.to_string(),
                })
            }
            _ => Err(serde::de::Error::custom(
                "tool_choice must be a string (\"auto\", \"none\", \"required\") or object ({\"type\": ..., \"name\": ...})",
            )),
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// UniversalResponse
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Unified response — replaces ChatResponse.
/// No `choices[]` wrapper — content is a flat ContentBlock array.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UniversalResponse {
    pub id: String,
    pub model: String,

    /// Output content — full ContentBlock array preserving all provider semantics.
    pub content: Vec<ContentBlock>,

    /// Stop reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<StopReason>,

    /// Token usage.
    pub usage: Usage,

    /// Provider-originated creation timestamp (epoch seconds).
    /// Preserves the provider's original value for wire format fidelity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,

    /// Cost breakdown (populated by gateway billing layer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<CostBreakdown>,

    /// Session metadata (populated when session_id is present in request).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionInfo>,

    /// Response status (Responses API concept).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ResponseStatus>,

    /// Provider-specific metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_metadata: Option<Value>,
}

/// Cost breakdown in USD.
///
/// `provider_cost_usd` is the upstream provider's charge.
/// `service_fee_usd` is the gateway's service fee on top.
/// `total_usd = provider_cost_usd + service_fee_usd`.
///
/// All USD fields are serialized to 6 decimal places to avoid
/// floating-point precision artifacts in JSON output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostBreakdown {
    #[serde(serialize_with = "serialize_usd_6dp")]
    pub total_usd: f64,
    #[serde(serialize_with = "serialize_usd_6dp")]
    pub provider_cost_usd: f64,
    #[serde(serialize_with = "serialize_usd_6dp")]
    pub service_fee_usd: f64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_usd_6dp_opt"
    )]
    pub cache_savings_usd: Option<f64>,
    #[serde(default = "CostBreakdown::default_currency")]
    pub currency: String,
}

impl Default for CostBreakdown {
    fn default() -> Self {
        Self {
            total_usd: 0.0,
            provider_cost_usd: 0.0,
            service_fee_usd: 0.0,
            cache_savings_usd: None,
            currency: "USD".to_string(),
        }
    }
}

impl CostBreakdown {
    fn default_currency() -> String {
        "USD".to_string()
    }
}

/// Serialize f64 to 6 decimal places (e.g. 0.002500 instead of 0.0024999999999999996).
/// Non-finite values (NaN, Infinity) are clamped to 0.0 so cost metadata
/// never causes response serialization failure.
fn serialize_usd_6dp<S: serde::Serializer>(val: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if !val.is_finite() {
        return serializer.serialize_f64(0.0);
    }
    // Round to 6 decimal places to eliminate floating-point noise
    let rounded = (val * 1_000_000.0).round() / 1_000_000.0;
    serializer.serialize_f64(rounded)
}

/// Serialize Option<f64> to 6 decimal places.
fn serialize_usd_6dp_opt<S: serde::Serializer>(
    val: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match val {
        Some(v) => serialize_usd_6dp(v, serializer),
        None => serializer.serialize_none(),
    }
}

/// Session lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Active,
    Completed,
    Expired,
}

/// Session metadata returned in responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    pub session_id: String,
    pub turn: i32,
    pub status: SessionStatus,
}

impl UniversalResponse {
    /// Check if response contains any ToolUse blocks.
    pub fn has_tool_use(&self) -> bool {
        self.content
            .iter()
            .any(|b| matches!(b, ContentBlock::ToolUse { .. }))
    }

    /// Extract all ToolUse blocks.
    pub fn tool_use_blocks(&self) -> Vec<&ContentBlock> {
        self.content
            .iter()
            .filter(|b| matches!(b, ContentBlock::ToolUse { .. }))
            .collect()
    }

    /// Get concatenated text content from the response.
    pub fn text_content(&self) -> String {
        self.content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }
}

/// Response status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseStatus {
    Completed,
    Failed,
    InProgress,
    Incomplete,
}

/// Stop reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// Normal completion (Anthropic: end_turn, OpenAI: stop).
    Stop,
    /// Token limit reached.
    MaxTokens,
    /// Tool call pending.
    ToolUse,
    /// Content filtered.
    ContentFilter,
    /// Error occurred.
    Error,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Usage
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Token usage statistics.
///
/// Token accounting: `output_tokens` is the total output token count, which
/// **includes** `thinking_tokens` when present. The `thinking_tokens` field
/// breaks out the reasoning portion for cost analysis (some providers bill
/// thinking tokens at a different rate).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    /// Thinking/reasoning tokens consumed (already included in `output_tokens`).
    /// Provided separately for cost breakdown since providers may bill these differently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_tokens: Option<u32>,
    /// Tokens written to prompt cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_creation_tokens: Option<u32>,
    /// Tokens read from prompt cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read_tokens: Option<u32>,
    /// Search queries count (affects billing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_queries: Option<u32>,
}

impl Usage {
    /// Total tokens (input + output).
    pub fn total_tokens(&self) -> u32 {
        self.input_tokens + self.output_tokens
    }
}

/// Provider metadata (pass-through).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMetadata {
    pub provider: String,
    pub data: Value,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Tests
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_text_constructor() {
        let msg = UniversalMessage::text(Role::User, "Hello");
        assert_eq!(msg.role, Role::User);
        assert_eq!(msg.text_content(), "Hello");
        assert!(msg.is_text_only());
    }

    #[test]
    fn test_message_text_content_multi_block() {
        let msg = UniversalMessage::with_blocks(
            Role::Assistant,
            vec![
                ContentBlock::Thinking {
                    thinking: "Let me think...".into(),
                    signature: None,
                    summary: None,
                    redacted: false,
                },
                ContentBlock::Text {
                    text: "Hello ".into(),
                    cache_control: None,
                    annotations: None,
                },
                ContentBlock::Text {
                    text: "World".into(),
                    cache_control: None,
                    annotations: None,
                },
            ],
        );
        assert_eq!(msg.text_content(), "Hello World");
        assert!(!msg.is_text_only());
    }

    #[test]
    fn test_deserialize_content_as_string() {
        let json = r#"{"role":"user","content":"Hello world"}"#;
        let msg: UniversalMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.role, Role::User);
        assert_eq!(msg.text_content(), "Hello world");
    }

    #[test]
    fn test_deserialize_content_as_array() {
        let json = r#"{"role":"assistant","content":[{"type":"text","text":"Hi"}]}"#;
        let msg: UniversalMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.role, Role::Assistant);
        assert_eq!(msg.text_content(), "Hi");
    }

    #[test]
    fn test_deserialize_content_with_thinking() {
        let json = r#"{
            "role": "assistant",
            "content": [
                {"type": "thinking", "thinking": "step 1", "redacted": false},
                {"type": "text", "text": "The answer is 42"}
            ]
        }"#;
        let msg: UniversalMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.text_content(), "The answer is 42");
        assert_eq!(msg.content.len(), 2);
    }

    #[test]
    fn test_serialize_single_text_as_string() {
        let msg = UniversalMessage::text(Role::User, "Hello");
        let json = serde_json::to_string(&msg).unwrap();
        // Single text block → serialized as string
        assert!(json.contains(r#""content":"Hello""#));
    }

    #[test]
    fn test_serialize_multi_block_as_array() {
        let msg = UniversalMessage::with_blocks(
            Role::Assistant,
            vec![
                ContentBlock::Text {
                    text: "Hi".into(),
                    cache_control: None,
                    annotations: None,
                },
                ContentBlock::ToolUse {
                    id: "tu_1".into(),
                    name: "get_weather".into(),
                    input: serde_json::json!({"city": "Beijing"}),
                },
            ],
        );
        let json = serde_json::to_string(&msg).unwrap();
        // Multi-block → serialized as array
        assert!(json.contains(r#""content":[{"type":"text""#));
    }

    #[test]
    fn test_serde_roundtrip_request() {
        let req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![UniversalMessage::text(Role::User, "Hello")],
            stream: false,
            ..Default::default()
        };
        let json = serde_json::to_string(&req).unwrap();
        let parsed: UniversalRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.model, "gpt-4");
        assert_eq!(parsed.messages.len(), 1);
        assert_eq!(parsed.messages[0].text_content(), "Hello");
    }

    #[test]
    fn test_serde_roundtrip_response() {
        let resp = UniversalResponse {
            id: "resp_1".into(),
            model: "claude-sonnet-4".into(),
            content: vec![ContentBlock::Text {
                text: "Hi there".into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: Some(ResponseStatus::Completed),
            provider_metadata: None,
            ..Default::default()
        };
        let json = serde_json::to_string(&resp).unwrap();
        let parsed: UniversalResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.id, "resp_1");
        assert_eq!(parsed.usage.input_tokens, 10);
        assert_eq!(parsed.stop_reason, Some(StopReason::Stop));
    }

    #[test]
    fn test_usage_total_tokens() {
        let u = Usage {
            input_tokens: 100,
            output_tokens: 50,
            ..Default::default()
        };
        assert_eq!(u.total_tokens(), 150);
    }

    #[test]
    fn test_role_serde() {
        assert_eq!(serde_json::to_string(&Role::System).unwrap(), r#""system""#);
        assert_eq!(
            serde_json::from_str::<Role>(r#""user""#).unwrap(),
            Role::User
        );
        assert_eq!(
            serde_json::from_str::<Role>(r#""assistant""#).unwrap(),
            Role::Assistant
        );
    }

    #[test]
    fn test_content_block_tool_use_serde() {
        let block = ContentBlock::ToolUse {
            id: "tu_1".into(),
            name: "calculator".into(),
            input: serde_json::json!({"expression": "2+2"}),
        };
        let json = serde_json::to_string(&block).unwrap();
        assert!(json.contains(r#""type":"tool_use""#));
        let parsed: ContentBlock = serde_json::from_str(&json).unwrap();
        if let ContentBlock::ToolUse { id, name, .. } = parsed {
            assert_eq!(id, "tu_1");
            assert_eq!(name, "calculator");
        } else {
            panic!("expected ToolUse");
        }
    }

    #[test]
    fn test_stop_reason_serde() {
        assert_eq!(
            serde_json::to_string(&StopReason::ToolUse).unwrap(),
            r#""tool_use""#
        );
        assert_eq!(
            serde_json::from_str::<StopReason>(r#""max_tokens""#).unwrap(),
            StopReason::MaxTokens
        );
    }

    #[test]
    fn test_tool_definition_function() {
        let json = r#"{"type":"function","name":"calc","description":"Calculate","parameters":{}}"#;
        let tool: ToolDefinition = serde_json::from_str(json).unwrap();
        if let ToolDefinition::Function { name, .. } = tool {
            assert_eq!(name, "calc");
        } else {
            panic!("expected Function");
        }
    }

    #[test]
    fn test_tool_definition_web_search() {
        let json = r#"{"type":"web_search","search_context_size":"medium"}"#;
        let tool: ToolDefinition = serde_json::from_str(json).unwrap();
        assert!(matches!(tool, ToolDefinition::WebSearch { .. }));
    }

    #[test]
    fn test_openai_compat_request_parse() {
        // Simulate an OpenAI-compatible request (content as string)
        let json = r#"{
            "model": "gpt-4",
            "messages": [
                {"role": "system", "content": "You are helpful"},
                {"role": "user", "content": "Hello"}
            ],
            "stream": false,
            "max_tokens": 1024
        }"#;
        let req: UniversalRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.model, "gpt-4");
        assert_eq!(req.messages.len(), 2);
        assert_eq!(req.messages[0].role, Role::System);
        assert_eq!(req.messages[0].text_content(), "You are helpful");
        assert_eq!(req.messages[1].role, Role::User);
        assert_eq!(req.messages[1].text_content(), "Hello");
        assert_eq!(req.max_tokens, Some(1024));
    }

    #[test]
    fn test_message_metadata_default_none() {
        let msg = UniversalMessage::text(Role::User, "Hi");
        assert!(msg.metadata.is_none());
    }

    #[test]
    fn test_message_metadata_serde_roundtrip() {
        let json = r#"{
            "role": "user",
            "content": "Hello",
            "metadata": {"source": "api", "priority": 1}
        }"#;
        let msg: UniversalMessage = serde_json::from_str(json).unwrap();
        assert!(msg.metadata.is_some());
        let meta = msg.metadata.as_ref().unwrap();
        assert_eq!(meta["source"], "api");
        assert_eq!(meta["priority"], 1);

        // Roundtrip
        let serialized = serde_json::to_string(&msg).unwrap();
        let parsed: UniversalMessage = serde_json::from_str(&serialized).unwrap();
        assert_eq!(parsed.metadata, msg.metadata);
    }

    #[test]
    fn test_message_metadata_omitted_when_none() {
        let msg = UniversalMessage::text(Role::User, "Hello");
        let json = serde_json::to_string(&msg).unwrap();
        assert!(!json.contains("metadata"));
    }

    #[test]
    fn test_message_metadata_absent_in_json() {
        let json = r#"{"role":"user","content":"Hello"}"#;
        let msg: UniversalMessage = serde_json::from_str(json).unwrap();
        assert!(msg.metadata.is_none());
    }

    // ── ConversionPolicy tests ──

    #[test]
    fn test_conversion_policy_default_is_graceful() {
        let policy = ConversionPolicy::default();
        assert_eq!(policy, ConversionPolicy::Graceful);
    }

    #[test]
    fn test_conversion_policy_serde_roundtrip() {
        let policies = [
            ConversionPolicy::Strict,
            ConversionPolicy::Graceful,
            ConversionPolicy::Silent,
        ];
        for p in &policies {
            let json = serde_json::to_string(p).unwrap();
            let parsed: ConversionPolicy = serde_json::from_str(&json).unwrap();
            assert_eq!(*p, parsed);
        }
    }

    #[test]
    fn test_conversion_policy_serde_snake_case() {
        assert_eq!(
            serde_json::to_string(&ConversionPolicy::Strict).unwrap(),
            r#""strict""#
        );
        assert_eq!(
            serde_json::to_string(&ConversionPolicy::Graceful).unwrap(),
            r#""graceful""#
        );
        assert_eq!(
            serde_json::to_string(&ConversionPolicy::Silent).unwrap(),
            r#""silent""#
        );
    }

    // ── CostBreakdown tests ──

    #[test]
    fn test_cost_breakdown_default() {
        let cost = CostBreakdown::default();
        assert_eq!(cost.total_usd, 0.0);
        assert_eq!(cost.provider_cost_usd, 0.0);
        assert_eq!(cost.service_fee_usd, 0.0);
        assert!(cost.cache_savings_usd.is_none());
        assert_eq!(cost.currency, "USD");
    }

    #[test]
    fn test_cost_breakdown_serde_roundtrip() {
        let cost = CostBreakdown {
            total_usd: 0.003750,
            provider_cost_usd: 0.002500,
            service_fee_usd: 0.001250,
            cache_savings_usd: Some(0.000500),
            currency: "USD".to_string(),
        };
        let json = serde_json::to_string(&cost).unwrap();
        let parsed: CostBreakdown = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.total_usd, cost.total_usd);
        assert_eq!(parsed.provider_cost_usd, cost.provider_cost_usd);
        assert_eq!(parsed.service_fee_usd, cost.service_fee_usd);
        assert_eq!(parsed.cache_savings_usd, cost.cache_savings_usd);
    }

    #[test]
    fn test_cost_breakdown_skip_cache_savings_when_none() {
        let cost = CostBreakdown::default();
        let json = serde_json::to_string(&cost).unwrap();
        assert!(!json.contains("cache_savings_usd"));
    }

    // ── SessionInfo / SessionStatus tests ──

    #[test]
    fn test_session_status_serde() {
        assert_eq!(
            serde_json::to_string(&SessionStatus::Active).unwrap(),
            r#""active""#
        );
        assert_eq!(
            serde_json::to_string(&SessionStatus::Completed).unwrap(),
            r#""completed""#
        );
        assert_eq!(
            serde_json::to_string(&SessionStatus::Expired).unwrap(),
            r#""expired""#
        );
    }

    #[test]
    fn test_session_info_serde_roundtrip() {
        let info = SessionInfo {
            session_id: "sess_abc123".to_string(),
            turn: 3,
            status: SessionStatus::Active,
        };
        let json = serde_json::to_string(&info).unwrap();
        let parsed: SessionInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.session_id, info.session_id);
        assert_eq!(parsed.turn, info.turn);
        assert_eq!(parsed.status, SessionStatus::Active);
    }

    // ── ResponseFormatSpec tests ──

    #[test]
    fn test_response_format_spec_text() {
        let spec: ResponseFormatSpec = serde_json::from_str(r#"{"type":"text"}"#).unwrap();
        assert!(matches!(spec, ResponseFormatSpec::Text));
    }

    #[test]
    fn test_response_format_spec_json_object() {
        let spec: ResponseFormatSpec = serde_json::from_str(r#"{"type":"json_object"}"#).unwrap();
        assert!(matches!(spec, ResponseFormatSpec::JsonObject));
    }

    #[test]
    fn test_response_format_spec_json_schema() {
        let json = r#"{
            "type": "json_schema",
            "name": "my_schema",
            "schema": {"type": "object"},
            "strict": true
        }"#;
        let spec: ResponseFormatSpec = serde_json::from_str(json).unwrap();
        match spec {
            ResponseFormatSpec::JsonSchema { name, strict, .. } => {
                assert_eq!(name, "my_schema");
                assert!(strict);
            }
            _ => panic!("expected JsonSchema"),
        }
    }

    #[test]
    fn test_response_format_spec_openai_nested_json_schema() {
        // OpenAI sends json_schema fields nested under a "json_schema" key
        let json = r#"{
            "type": "json_schema",
            "json_schema": {
                "name": "my_schema",
                "schema": {"type": "object", "properties": {}},
                "strict": true
            }
        }"#;
        let spec: ResponseFormatSpec = serde_json::from_str(json).unwrap();
        match spec {
            ResponseFormatSpec::JsonSchema {
                name,
                strict,
                schema,
            } => {
                assert_eq!(name, "my_schema");
                assert!(strict);
                assert!(schema.get("properties").is_some());
            }
            _ => panic!("expected JsonSchema"),
        }
    }

    #[test]
    fn test_response_format_spec_unknown_type_rejected() {
        let result: Result<ResponseFormatSpec, _> = serde_json::from_str(r#"{"type":"xml"}"#);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("xml"),
            "error should mention the invalid type: {err}"
        );
    }

    #[test]
    fn test_cost_breakdown_no_precision_artifacts() {
        // 0.1 + 0.2 famously produces 0.30000000000000004 in f64
        let cost = CostBreakdown {
            total_usd: 0.1 + 0.2,
            provider_cost_usd: 0.1,
            service_fee_usd: 0.2,
            cache_savings_usd: None,
            currency: "USD".to_string(),
        };
        let json = serde_json::to_string(&cost).unwrap();
        // The serialized value should be 0.3, not 0.30000000000000004
        assert!(
            !json.contains("0.30000000000000004"),
            "f64 precision artifact leaked: {json}"
        );
        assert!(json.contains("0.3"), "should serialize as 0.3: {json}");
    }

    // ── ToolChoice manual Deserialize tests ──

    #[test]
    fn test_tool_choice_string_mode() {
        let tc: ToolChoice = serde_json::from_str(r#""auto""#).unwrap();
        assert!(matches!(tc, ToolChoice::Mode(ref s) if s == "auto"));
    }

    #[test]
    fn test_tool_choice_string_none() {
        let tc: ToolChoice = serde_json::from_str(r#""none""#).unwrap();
        assert!(matches!(tc, ToolChoice::Mode(ref s) if s == "none"));
    }

    #[test]
    fn test_tool_choice_named_function() {
        let json = r#"{"type":"function","name":"get_weather"}"#;
        let tc: ToolChoice = serde_json::from_str(json).unwrap();
        match tc {
            ToolChoice::Named { choice_type, name } => {
                assert_eq!(choice_type, "function");
                assert_eq!(name, "get_weather");
            }
            _ => panic!("expected Named"),
        }
    }

    #[test]
    fn test_tool_choice_rejects_empty_name() {
        let json = r#"{"type":"function","name":""}"#;
        let result: Result<ToolChoice, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn test_tool_choice_rejects_invalid_type() {
        let result: Result<ToolChoice, _> = serde_json::from_str("42");
        assert!(result.is_err());
    }
}
