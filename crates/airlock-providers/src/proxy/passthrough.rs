//! Pure passthrough proxy.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};

/// Passthrough proxy - forwards requests without protocol conversion.
/// Useful for custom backends or when you need raw forwarding.
pub struct Passthrough {
    cfg: ProviderConfig,
}

impl Passthrough {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self { cfg }
    }

    pub fn with_url(name: String, url: String) -> Self {
        Self::new(ProviderConfig {
            name,
            base_url: url,
            api_key: None,
            ..Default::default()
        })
    }
}

#[async_trait::async_trait]
impl Provider for Passthrough {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        // TODO: forward request as-is to base_url
        Err(ProviderError::Unavailable("not implemented".into()))
    }

    async fn chat_stream(&self, _req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        // TODO: forward stream as-is
        Err(ProviderError::Unavailable("not implemented".into()))
    }
}
