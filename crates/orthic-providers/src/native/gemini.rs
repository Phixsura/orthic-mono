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
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

use crate::HttpsConnector;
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
            .expect("failed to load TLS root certificates - ensure ca-certificates is installed")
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

    fn is_retryable(status: StatusCode) -> bool {
        status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS
    }

    fn retry_delay(&self, attempt: u32) -> Duration {
        let delay = self.cfg.retry_base_ms * 2u64.pow(attempt);
        let capped = delay.min(self.cfg.retry_cap_ms);
        // Apply jitter (0.7x - 1.3x) to prevent thundering herd on retries.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let jitter = 0.7 + (nanos % 600) as f64 / 1000.0;
        Duration::from_millis((capped as f64 * jitter) as u64)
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
        let body =
            wire::to_gemini_request_body(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let uri = self.endpoint(&req.model);
        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        for attempt in 0..=self.cfg.max_retries {
            if attempt > 0 {
                let delay = self.retry_delay(attempt - 1);
                debug_!(
                    attempt,
                    delay_ms = delay.as_millis(),
                    "retrying gemini request"
                );
                tokio::time::sleep(delay).await;
            }

            match self.do_request(&uri, body.clone()).await {
                Ok((status, resp_body)) => {
                    if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                        warn_!(status = %status, attempt, "retryable gemini error");
                        last_err = ProviderError::Request(format!(
                            "status {}: {}",
                            status,
                            String::from_utf8_lossy(&resp_body)
                        ));
                        continue;
                    }
                    return Self::parse_response(status, resp_body, &req.model);
                }
                Err(ProviderError::Timeout) if attempt < self.cfg.max_retries => {
                    warn_!(attempt, "gemini request timeout, retrying");
                    last_err = ProviderError::Timeout;
                    continue;
                }
                Err(e) => {
                    if matches!(&e, ProviderError::Request(_)) && attempt < self.cfg.max_retries {
                        warn_!(attempt, error = %e, "gemini connection error, retrying");
                        last_err = e;
                        continue;
                    }
                    return Err(e);
                }
            }
        }

        Err(last_err)
    }

    async fn chat_stream(
        &self,
        req: &crate::UniversalRequest,
    ) -> Result<ChatStream, ProviderError> {
        let body =
            wire::to_gemini_request_body(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let uri = self.stream_endpoint(&req.model);
        let connect_timeout = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %uri, "sending gemini stream request");

        // Retry connection phase only — once streaming starts, do not retry
        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        let resp = 'retry: {
            for attempt in 0..=self.cfg.max_retries {
                if attempt > 0 {
                    let delay = self.retry_delay(attempt - 1);
                    debug_!(
                        attempt,
                        delay_ms = delay.as_millis(),
                        "retrying gemini stream connection"
                    );
                    tokio::time::sleep(delay).await;
                }

                let request = match self.build_request(&uri, body.clone()) {
                    Ok(r) => r,
                    Err(e) => return Err(e),
                };

                match timeout(connect_timeout, self.client.request(request)).await {
                    Ok(Ok(r)) => {
                        let status = r.status();
                        if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                            warn_!(status = %status, attempt, "retryable gemini stream error");
                            last_err = ProviderError::Request(format!("status {}", status));
                            continue;
                        }
                        break 'retry r;
                    }
                    Ok(Err(e)) if attempt < self.cfg.max_retries => {
                        warn_!(attempt, error = %e, "gemini stream connection error, retrying");
                        last_err = ProviderError::Request(e.to_string());
                        continue;
                    }
                    Ok(Err(e)) => return Err(ProviderError::Request(e.to_string())),
                    Err(_) if attempt < self.cfg.max_retries => {
                        warn_!(attempt, "gemini stream connection timeout, retrying");
                        last_err = ProviderError::Timeout;
                        continue;
                    }
                    Err(_) => return Err(ProviderError::Timeout),
                }
            }
            return Err(last_err);
        };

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

        // Convert Gemini SSE → OpenAI SSE so StreamTracker works.
        // SseLineBuffer prevents data loss from TCP chunk splitting.
        let model = req.model.clone();
        let line_buf = std::sync::Mutex::new(wire::stream::SseLineBuffer::new());
        let stream = resp
            .into_body()
            .into_data_stream()
            .filter_map(move |result| {
                let model = model.clone();
                let out = match result {
                    Ok(bytes) => line_buf
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .feed(&bytes)
                        .map(|complete| {
                            Ok(wire::stream::convert_gemini_sse_to_openai(
                                &complete, &model,
                            ))
                        }),
                    Err(e) => Some(Err(ProviderError::Request(e.to_string()))),
                };
                futures::future::ready(out)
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
