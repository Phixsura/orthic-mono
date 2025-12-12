//! vLLM inference server (OpenAI-compatible).

use super::CompatibleAdapter;
use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

pub struct Vllm {
    inner: CompatibleAdapter,
}

impl Vllm {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self {
            inner: CompatibleAdapter::new(cfg),
        }
    }

    pub fn with_url(url: String) -> Self {
        Self::new(ProviderConfig {
            name: "vllm".into(),
            base_url: url,
            api_key: None,
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Vllm {
    fn name(&self) -> &str {
        "vllm"
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.inner.chat(req).await
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        self.inner.chat_stream(req).await
    }
}
