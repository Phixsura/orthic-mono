//! Zhipu AI (智谱) provider (OpenAI-compatible).

use super::CompatibleAdapter;
use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

pub struct Zhipu {
    inner: CompatibleAdapter,
}

impl Zhipu {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self {
            inner: CompatibleAdapter::new(cfg),
        }
    }

    pub fn with_api_key(api_key: String) -> Self {
        Self::new(ProviderConfig {
            name: "zhipu".into(),
            base_url: "https://open.bigmodel.cn/api/paas/v4".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Zhipu {
    fn name(&self) -> &str {
        "zhipu"
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.inner.chat(req).await
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        self.inner.chat_stream(req).await
    }
}
