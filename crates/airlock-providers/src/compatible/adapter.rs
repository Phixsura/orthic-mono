//! Generic OpenAI-compatible adapter.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};
use bytes::Bytes;
use futures::stream::StreamExt;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use std::sync::Arc;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Generic adapter for any OpenAI-compatible provider.
pub struct CompatibleAdapter {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl CompatibleAdapter {
    pub fn new(cfg: ProviderConfig) -> Self {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .build();

        let client = Client::builder(TokioExecutor::new()).build(connector);

        Self {
            cfg,
            client: Arc::new(client),
        }
    }

    fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.cfg.base_url.trim_end_matches('/'))
    }
}

#[async_trait::async_trait]
impl Provider for CompatibleAdapter {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let body = serde_json::to_vec(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(&self.endpoint())
            .header("content-type", "application/json");

        if let Some(ref key) = self.cfg.api_key {
            builder = builder.header("authorization", format!("Bearer {}", key));
        }

        let request = builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        tracing::debug!(uri = %self.endpoint(), "sending request to provider");

        let resp = self
            .client
            .request(request)
            .await
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();
        let body = resp
            .collect()
            .await
            .map_err(|e| ProviderError::Request(e.to_string()))?
            .to_bytes();

        if status == 401 || status == 403 {
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        if status == 429 {
            return Err(ProviderError::RateLimited);
        }

        if !status.is_success() {
            return Err(ProviderError::Request(format!(
                "status {}: {}",
                status,
                String::from_utf8_lossy(&body)
            )));
        }

        serde_json::from_slice(&body).map_err(|e| {
            ProviderError::Request(format!(
                "parse error: {} body: {}",
                e,
                String::from_utf8_lossy(&body)
            ))
        })
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        let mut stream_req = req.clone();
        stream_req.stream = true;

        let body =
            serde_json::to_vec(&stream_req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(&self.endpoint())
            .header("content-type", "application/json");

        if let Some(ref key) = self.cfg.api_key {
            builder = builder.header("authorization", format!("Bearer {}", key));
        }

        let request = builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let resp = self
            .client
            .request(request)
            .await
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp
                .collect()
                .await
                .map_err(|e| ProviderError::Request(e.to_string()))?
                .to_bytes();
            return Err(ProviderError::Request(format!(
                "status {}: {}",
                status,
                String::from_utf8_lossy(&body)
            )));
        }

        let stream = resp.into_body().into_data_stream().map(|result| {
            result
                .map(|frame| frame)
                .map_err(|e| ProviderError::Request(e.to_string()))
        });

        Ok(Box::pin(stream))
    }
}
