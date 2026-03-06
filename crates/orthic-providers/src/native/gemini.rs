//! Google Gemini native provider.
//!
//! Sends requests using the Gemini API format:
//!   POST {base_url}/v1beta/models/{model}:generateContent
//!   POST {base_url}/v1beta/models/{model}:streamGenerateContent?alt=sse
//!
//! Auth uses `x-goog-api-key` header (not Bearer token).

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

/// Google Gemini native provider.
pub struct Gemini {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl Gemini {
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
            name: "gemini".into(),
            base_url: "https://generativelanguage.googleapis.com".into(),
            api_key: Some(api_key),
            ..Default::default()
        })
    }

    fn endpoint(&self, model: &str) -> String {
        let safe_model = sanitize_model_name(model);
        format!(
            "{}/v1beta/models/{}:generateContent",
            self.cfg.base_url.trim_end_matches('/'),
            safe_model
        )
    }

    fn stream_endpoint(&self, model: &str) -> String {
        let safe_model = sanitize_model_name(model);
        format!(
            "{}/v1beta/models/{}:streamGenerateContent?alt=sse",
            self.cfg.base_url.trim_end_matches('/'),
            safe_model
        )
    }

    fn build_request(
        &self,
        uri: &str,
        body: Vec<u8>,
    ) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let api_key = self
            .cfg
            .api_key
            .as_ref()
            .ok_or_else(|| ProviderError::Auth("API key required".into()))?;

        hyper::Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("x-goog-api-key", api_key.as_str())
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    async fn do_request(
        &self,
        uri: &str,
        body: Vec<u8>,
    ) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(uri, body)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %uri, timeout_ms = self.cfg.timeout_ms, "sending gemini request");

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
        model: &str,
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

        let mut resp = wire::parse_gemini_response(&body).map_err(|e| {
            ProviderError::Request(format!(
                "parse error: {} body: {}",
                e,
                String::from_utf8_lossy(&body)
            ))
        })?;

        // Gemini modelVersion may differ from request model; ensure model field is set
        if resp.model.is_empty() {
            resp.model = model.to_string();
        }

        Ok(resp)
    }
}

#[async_trait::async_trait]
impl Provider for Gemini {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(
        &self,
        req: &crate::UniversalRequest,
    ) -> Result<crate::UniversalResponse, ProviderError> {
        let body = wire::to_gemini_request_body(req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let uri = self.endpoint(&req.model);
        let (status, resp_body) = self.do_request(&uri, body).await?;
        Self::parse_response(status, resp_body, &req.model)
    }

    async fn chat_stream(
        &self,
        req: &crate::UniversalRequest,
    ) -> Result<ChatStream, ProviderError> {
        let body = wire::to_gemini_request_body(req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let uri = self.stream_endpoint(&req.model);
        let request = self.build_request(&uri, body)?;

        let connect_timeout = Duration::from_secs(30);

        debug_!(uri = %uri, "sending gemini stream request");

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

        // Convert Gemini SSE → OpenAI SSE so StreamTracker works
        let model = req.model.clone();
        let stream = resp.into_body().into_data_stream().map(move |result| {
            let model = model.clone();
            result
                .map(move |bytes| {
                    wire::stream::convert_gemini_sse_to_openai(&bytes, &model)
                })
                .map_err(|e| ProviderError::Request(e.to_string()))
        });

        Ok(Box::pin(stream))
    }
}

/// Sanitize model name for URL interpolation to prevent path injection.
fn sanitize_model_name(model: &str) -> String {
    model
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .collect()
}
