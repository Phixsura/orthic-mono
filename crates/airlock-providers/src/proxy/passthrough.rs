//! Pure passthrough proxy.
//!
//! Forwards requests to the upstream backend without any protocol conversion.
//! The request body is sent as-is and the response is returned as-is.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::debug_;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Passthrough proxy - forwards requests without protocol conversion.
/// Useful for custom backends or when you need raw forwarding.
pub struct Passthrough {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl Passthrough {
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

    pub fn with_url(name: String, url: String) -> Self {
        Self::new(ProviderConfig {
            name,
            base_url: url,
            api_key: None,
            ..Default::default()
        })
    }

    fn endpoint(&self) -> String {
        format!(
            "{}/chat/completions",
            self.cfg.base_url.trim_end_matches('/')
        )
    }

    fn build_request(&self, body: Vec<u8>) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(self.endpoint())
            .header("content-type", "application/json");

        if let Some(ref key) = self.cfg.api_key {
            builder = builder.header("authorization", format!("Bearer {}", key));
        }

        builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }
}

#[async_trait::async_trait]
impl Provider for Passthrough {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let body = serde_json::to_vec(req).map_err(|e| ProviderError::Request(e.to_string()))?;
        let request = self.build_request(body)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), "passthrough request");

        let resp = timeout(timeout_duration, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();
        let body = timeout(timeout_duration, resp.collect())
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?
            .to_bytes();

        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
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
        let request = self.build_request(body)?;

        let connect_timeout = Duration::from_secs(30);

        debug_!(uri = %self.endpoint(), "passthrough stream request");

        let resp = timeout(connect_timeout, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();

        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            let body = resp
                .collect()
                .await
                .map_err(|e| ProviderError::Request(e.to_string()))?
                .to_bytes();
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::RateLimited);
        }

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

        // Pass through stream as-is without transformation
        let stream = resp
            .into_body()
            .into_data_stream()
            .map(|result| result.map_err(|e| ProviderError::Request(e.to_string())));

        Ok(Box::pin(stream))
    }
}
