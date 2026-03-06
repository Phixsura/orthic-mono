//! Responses API native provider.
//!
//! Sends requests directly using the Responses API format (POST /v1/responses)
//! for providers that natively support it (e.g. OpenAI Responses API).
//! Converts upstream responses and SSE events back to OpenAI-compatible format
//! so the existing pipeline (StreamTracker etc.) continues to work.

use crate::traits::ProviderConfig;
use crate::wire;
use crate::{ChatStream, Provider, ProviderError};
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

/// Responses API native provider.
pub struct ResponsesApi {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl ResponsesApi {
    pub fn new(cfg: ProviderConfig) -> Self {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_only()
            .enable_http1()
            .enable_http2()
            .build();

        let client = Client::builder(TokioExecutor::new()).build(connector);

        Self {
            cfg,
            client: Arc::new(client),
        }
    }

    pub fn with_api_key(api_key: String) -> Self {
        Self::new(ProviderConfig {
            name: "responses".into(),
            base_url: "https://api.openai.com".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }

    fn endpoint(&self) -> String {
        format!(
            "{}/v1/responses",
            self.cfg.base_url.trim_end_matches('/')
        )
    }

    fn build_request(
        &self,
        body: Vec<u8>,
    ) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let api_key = self
            .cfg
            .api_key
            .as_ref()
            .ok_or_else(|| ProviderError::Auth("API key required".into()))?;

        hyper::Request::builder()
            .method("POST")
            .uri(self.endpoint())
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", api_key))
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    async fn do_request(
        &self,
        body: Vec<u8>,
    ) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(body)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), timeout_ms = self.cfg.timeout_ms, "sending responses api request");

        let resp = timeout(timeout_duration, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();
        let body = timeout(
            timeout_duration,
            crate::collect_body_limited(resp.into_body()),
        )
        .await
        .map_err(|_| ProviderError::Timeout)??;

        Ok((status, body))
    }

    fn parse_response(
        status: StatusCode,
        body: Bytes,
    ) -> Result<crate::UniversalResponse, ProviderError> {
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

        wire::parse_responses_response(&body).map_err(|e| {
            ProviderError::Request(format!(
                "parse error: {} body: {}",
                e,
                String::from_utf8_lossy(&body)
            ))
        })
    }
}

#[async_trait::async_trait]
impl Provider for ResponsesApi {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(
        &self,
        req: &crate::UniversalRequest,
    ) -> Result<crate::UniversalResponse, ProviderError> {
        let body = wire::to_responses_request_body(req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let (status, resp_body) = self.do_request(body).await?;
        Self::parse_response(status, resp_body)
    }

    async fn chat_stream(
        &self,
        req: &crate::UniversalRequest,
    ) -> Result<ChatStream, ProviderError> {
        // Build request body with stream=true injected
        let mut body_value: serde_json::Value =
            serde_json::from_slice(&wire::to_responses_request_body(req)
                .map_err(|e| ProviderError::Request(e.to_string()))?)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        body_value["stream"] = serde_json::Value::Bool(true);

        let body = serde_json::to_vec(&body_value)
            .map_err(|e| ProviderError::Request(e.to_string()))?;
        let request = self.build_request(body)?;

        let connect_timeout = Duration::from_secs(30);

        debug_!(uri = %self.endpoint(), "sending responses api stream request");

        let resp = timeout(connect_timeout, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = resp.status();

        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            let body = crate::collect_body_limited(resp.into_body()).await?;
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::RateLimited);
        }

        if !status.is_success() {
            let body = crate::collect_body_limited(resp.into_body()).await?;
            return Err(ProviderError::Request(format!(
                "status {}: {}",
                status,
                String::from_utf8_lossy(&body)
            )));
        }

        // Convert upstream Responses SSE to OpenAI SSE so StreamTracker works.
        let model = req.model.clone();
        let stream = resp.into_body().into_data_stream().map(move |result| {
            let model = model.clone();
            result
                .map(move |bytes| {
                    wire::stream::convert_responses_sse_to_openai(&bytes, &model)
                })
                .map_err(|e| ProviderError::Request(e.to_string()))
        });

        Ok(Box::pin(stream))
    }
}
