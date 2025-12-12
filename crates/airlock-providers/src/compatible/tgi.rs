//! HuggingFace Text Generation Inference (OpenAI-compatible).

use super::CompatibleAdapter;
use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

pub struct Tgi {
    inner: CompatibleAdapter,
}

impl Tgi {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self {
            inner: CompatibleAdapter::new(cfg),
        }
    }

    pub fn with_url(url: String) -> Self {
        Self::new(ProviderConfig {
            name: "tgi".into(),
            base_url: url,
            api_key: None,
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Tgi {
    fn name(&self) -> &str {
        "tgi"
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.inner.chat(req).await
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        self.inner.chat_stream(req).await
    }
}
