//! Generic OpenAI-compatible adapter.

use crate::traits::ProviderConfig;
use crate::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

const RETRY_BASE_MS: u64 = 1000;
const RETRY_CAP_MS: u64 = 30000;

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
        format!(
            "{}/chat/completions",
            self.cfg.base_url.trim_end_matches('/')
        )
    }

    fn build_request(&self, body: Vec<u8>) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(&self.endpoint())
            .header("content-type", "application/json");

        if let Some(ref key) = self.cfg.api_key {
            builder = builder.header("authorization", format!("Bearer {}", key));
        }

        builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    fn is_retryable(status: StatusCode) -> bool {
        status.is_server_error() // 5xx
    }

    fn retry_delay(attempt: u32) -> Duration {
        let delay = RETRY_BASE_MS * 2u64.pow(attempt);
        Duration::from_millis(delay.min(RETRY_CAP_MS))
    }

    async fn do_request(
        &self,
        body: Vec<u8>,
    ) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(body)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        tracing::debug!(uri = %self.endpoint(), timeout_ms = self.cfg.timeout_ms, "sending request");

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

        Ok((status, body))
    }

    fn parse_response(status: StatusCode, body: Bytes) -> Result<ChatResponse, ProviderError> {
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
}

#[async_trait::async_trait]
impl Provider for CompatibleAdapter {
    fn name(&self) -> &str {
        &self.cfg.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let body = serde_json::to_vec(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        for attempt in 0..=self.cfg.max_retries {
            if attempt > 0 {
                let delay = Self::retry_delay(attempt - 1);
                tracing::debug!(attempt, delay_ms = delay.as_millis(), "retrying request");
                tokio::time::sleep(delay).await;
            }

            match self.do_request(body.clone()).await {
                Ok((status, resp_body)) => {
                    if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                        tracing::warn!(status = %status, attempt, "retryable error");
                        last_err = ProviderError::Request(format!(
                            "status {}: {}",
                            status,
                            String::from_utf8_lossy(&resp_body)
                        ));
                        continue;
                    }
                    return Self::parse_response(status, resp_body);
                }
                Err(ProviderError::Timeout) if attempt < self.cfg.max_retries => {
                    tracing::warn!(attempt, "request timeout, retrying");
                    last_err = ProviderError::Timeout;
                    continue;
                }
                Err(e) => {
                    // Connection errors are retryable
                    if matches!(&e, ProviderError::Request(_)) && attempt < self.cfg.max_retries {
                        tracing::warn!(attempt, error = %e, "connection error, retrying");
                        last_err = e;
                        continue;
                    }
                    return Err(e);
                }
            }
        }

        Err(last_err)
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        let mut stream_req = req.clone();
        stream_req.stream = true;

        let body =
            serde_json::to_vec(&stream_req).map_err(|e| ProviderError::Request(e.to_string()))?;
        let request = self.build_request(body)?;

        // Only timeout on connection, not on streaming reads
        let connect_timeout = Duration::from_secs(30);

        tracing::debug!(uri = %self.endpoint(), "sending stream request");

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

        let stream = resp.into_body().into_data_stream().map(|result| {
            result
                .map(|frame| frame)
                .map_err(|e| ProviderError::Request(e.to_string()))
        });

        Ok(Box::pin(stream))
    }
}
