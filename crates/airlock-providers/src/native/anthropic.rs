//! Anthropic native provider.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

pub struct Anthropic {
    cfg: ProviderConfig,
}

impl Anthropic {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self { cfg }
    }

    pub fn with_api_key(api_key: String) -> Self {
        Self::new(ProviderConfig {
            name: "anthropic".into(),
            base_url: "https://api.anthropic.com/v1".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Anthropic {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        // TODO: implement native Anthropic Messages API
        Err(ProviderError::Unavailable("not implemented".into()))
    }

    async fn chat_stream(&self, _req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        // TODO: implement
        Err(ProviderError::Unavailable("not implemented".into()))
    }
}
