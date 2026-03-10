//! LLM provider abstraction with two modes:
//! - Compatible: OpenAI, DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM (OpenAI-compatible)
//! - Native: Anthropic (provider-specific APIs, requires format conversion)

mod error;
mod registry;
mod traits;
mod types;
pub mod wire;

/// Shared HTTPS connector type used across all provider implementations.
pub type HttpsConnector =
    hyper_rustls::HttpsConnector<hyper_util::client::legacy::connect::HttpConnector>;

/// Maximum response body size (10 MB). Prevents OOM from malicious/buggy providers.
pub const MAX_RESPONSE_BODY_SIZE: usize = 10 * 1024 * 1024;

/// Collect response body with a size limit to prevent OOM.
///
/// Returns `ProviderError::Request` if the body exceeds `MAX_RESPONSE_BODY_SIZE`.
pub async fn collect_body_limited(
    body: hyper::body::Incoming,
) -> Result<bytes::Bytes, ProviderError> {
    use http_body_util::BodyExt;

    let collected = http_body_util::Limited::new(body, MAX_RESPONSE_BODY_SIZE)
        .collect()
        .await
        .map_err(|e| ProviderError::Request(format!("response body error: {}", e)))?;

    Ok(collected.to_bytes())
}

pub mod compatible;
pub mod native;

pub use error::ProviderError;
pub use registry::ProviderRegistry;
pub use traits::{ChatStream, Provider, ProviderConfig, StreamItem};
pub use types::{
    Annotation, AudioSource, BuiltinToolStatus, CacheControl, ContentBlock, ConversionPolicy,
    CostBreakdown, DocumentSource, ImageSource, ProviderMetadata, ResponseFormatSpec,
    ResponseStatus, Role, SessionInfo, SessionStatus, StopReason, StreamOptions, ThinkingConfig,
    ToolChoice, ToolDefinition, ToolResultContent, UniversalMessage, UniversalRequest,
    UniversalResponse, Usage,
};

// Re-export providers
pub use compatible::{CompatibleAdapter, DeepSeek, Moonshot, Ollama, Qwen, Tgi, Vllm, Zhipu};
pub use native::{Anthropic, Gemini, ResponsesApi};
