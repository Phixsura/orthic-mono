//! Provider trait definitions.

use crate::{ProviderError, UniversalRequest, UniversalResponse};
use bytes::Bytes;
use std::pin::Pin;

pub type StreamItem = Result<Bytes, ProviderError>;
pub type ChatStream = Pin<Box<dyn futures::Stream<Item = StreamItem> + Send + Sync>>;

/// LLM provider interface.
#[async_trait::async_trait]
pub trait Provider: Send + Sync {
    /// Provider name identifier.
    fn name(&self) -> &str;

    /// Non-streaming chat completion.
    async fn chat(&self, req: &UniversalRequest) -> Result<UniversalResponse, ProviderError>;

    /// Streaming chat completion.
    async fn chat_stream(&self, req: &UniversalRequest) -> Result<ChatStream, ProviderError>;

    /// Check if provider is available.
    fn is_available(&self) -> bool {
        true
    }
}

/// Provider configuration.
#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub name: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout_ms: u64,
    pub max_retries: u32,
    /// Base delay for retry backoff in milliseconds.
    pub retry_base_ms: u64,
    /// Maximum delay for retry backoff in milliseconds.
    pub retry_cap_ms: u64,
    /// Extra HTTP headers to include in every provider request.
    pub extra_headers: Vec<(String, String)>,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            base_url: String::new(),
            api_key: None,
            timeout_ms: 30000,
            max_retries: 3,
            retry_base_ms: 1000,
            retry_cap_ms: 30000,
            extra_headers: Vec::new(),
        }
    }
}
