//! Moonshot AI provider (OpenAI-compatible).

use super::CompatibleAdapter;
use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

pub struct Moonshot {
    inner: CompatibleAdapter,
}

impl Moonshot {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self {
            inner: CompatibleAdapter::new(cfg),
        }
    }

    pub fn with_api_key(api_key: String) -> Self {
        Self::new(ProviderConfig {
            name: "moonshot".into(),
            base_url: "https://api.moonshot.cn/v1".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Moonshot {
    fn name(&self) -> &str {
        "moonshot"
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.inner.chat(req).await
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        self.inner.chat_stream(req).await
    }
}
