//! Ollama local inference (OpenAI-compatible).

use super::CompatibleAdapter;
use crate::traits::ProviderConfig;
use crate::{ChatStream, Provider, ProviderError, UniversalRequest, UniversalResponse};

pub struct Ollama {
    inner: CompatibleAdapter,
}

impl Ollama {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self {
            inner: CompatibleAdapter::new(cfg),
        }
    }

    pub fn local() -> Self {
        Self::new(ProviderConfig {
            name: "ollama".into(),
            base_url: "http://localhost:11434/v1".into(),
            api_key: None,
            ..Default::default()
        })
    }

    pub fn with_url(url: String) -> Self {
        Self::new(ProviderConfig {
            name: "ollama".into(),
            base_url: url,
            api_key: None,
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Ollama {
    fn name(&self) -> &str {
        "ollama"
    }

    async fn chat(&self, req: &UniversalRequest) -> Result<UniversalResponse, ProviderError> {
        self.inner.chat(req).await
    }

    async fn chat_stream(&self, req: &UniversalRequest) -> Result<ChatStream, ProviderError> {
        self.inner.chat_stream(req).await
    }
}
