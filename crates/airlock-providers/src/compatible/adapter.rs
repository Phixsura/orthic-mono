//! Generic OpenAI-compatible adapter.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

/// Generic adapter for any OpenAI-compatible provider.
/// This is the base implementation used by DeepSeek, Zhipu, Moonshot, etc.
pub struct CompatibleAdapter {
    cfg: ProviderConfig,
}

impl CompatibleAdapter {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self { cfg }
    }
}

#[async_trait::async_trait]
impl Provider for CompatibleAdapter {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        // TODO: implement generic OpenAI-compatible request
        // POST {base_url}/chat/completions with standard format
        Err(ProviderError::Unavailable("not implemented".into()))
    }

    async fn chat_stream(&self, _req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        // TODO: implement SSE streaming
        Err(ProviderError::Unavailable("not implemented".into()))
    }
}
