//! OpenAI native provider.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

pub struct OpenAI {
    cfg: ProviderConfig,
}

impl OpenAI {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self { cfg }
    }

    pub fn with_api_key(api_key: String) -> Self {
        Self::new(ProviderConfig {
            name: "openai".into(),
            base_url: "https://api.openai.com/v1".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for OpenAI {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        // TODO: implement native OpenAI API
        Err(ProviderError::Unavailable("not implemented".into()))
    }

    async fn chat_stream(&self, _req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        // TODO: implement
        Err(ProviderError::Unavailable("not implemented".into()))
    }
}
