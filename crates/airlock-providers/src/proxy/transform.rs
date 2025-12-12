//! Transform proxy with request/response modification.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};
use std::sync::Arc;

/// Request transformer function type.
pub type RequestTransformer = Arc<dyn Fn(&ChatRequest) -> ChatRequest + Send + Sync>;

/// Response transformer function type.
pub type ResponseTransformer = Arc<dyn Fn(ChatResponse) -> ChatResponse + Send + Sync>;

/// Transform proxy - applies transformations to requests/responses.
pub struct Transform {
    cfg: ProviderConfig,
    request_transform: Option<RequestTransformer>,
    response_transform: Option<ResponseTransformer>,
}

impl Transform {
    pub fn new(cfg: ProviderConfig) -> Self {
        Self {
            cfg,
            request_transform: None,
            response_transform: None,
        }
    }

    pub fn with_request_transform(mut self, f: RequestTransformer) -> Self {
        self.request_transform = Some(f);
        self
    }

    pub fn with_response_transform(mut self, f: ResponseTransformer) -> Self {
        self.response_transform = Some(f);
        self
    }
}

#[async_trait::async_trait]
impl Provider for Transform {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        // Apply request transform if configured
        let _transformed_req = match &self.request_transform {
            Some(f) => f(req),
            None => req.clone(),
        };

        // TODO: forward transformed request
        // TODO: apply response transform
        Err(ProviderError::Unavailable("not implemented".into()))
    }

    async fn chat_stream(&self, _req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        // TODO: implement with transforms
        Err(ProviderError::Unavailable("not implemented".into()))
    }
}
