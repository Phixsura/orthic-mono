//! Generic OpenAI-compatible adapter.

use crate::traits::ProviderConfig;
use crate::{ChatStream, Provider, ProviderError, UniversalRequest, UniversalResponse};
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

/// Generic adapter for any OpenAI-compatible provider.
pub struct CompatibleAdapter {
    cfg: ProviderConfig,
    client: Arc<HttpClient>,
}

impl CompatibleAdapter {
    pub fn new(cfg: ProviderConfig) -> Self {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("failed to load TLS root certificates - ensure ca-certificates is installed")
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
            .uri(self.endpoint())
            .header("content-type", "application/json");

        if let Some(ref key) = self.cfg.api_key {
            builder = builder.header("authorization", format!("Bearer {}", key));
        }

        for (name, value) in &self.cfg.extra_headers {
            builder = builder.header(name.as_str(), value.as_str());
        }

        builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    fn is_retryable(status: StatusCode) -> bool {
        status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS
    }

    fn retry_delay(&self, attempt: u32) -> Duration {
        let delay = self.cfg.retry_base_ms * 2u64.pow(attempt);
        let capped = delay.min(self.cfg.retry_cap_ms);
        // Apply jitter (0.7x - 1.3x) to prevent thundering herd on retries.
        // Uses time-based hash instead of rand dependency.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let jitter = 0.7 + (nanos % 600) as f64 / 1000.0; // 0.7 to 1.3
        Duration::from_millis((capped as f64 * jitter) as u64)
    }

    async fn do_request(&self, body: Vec<u8>) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(body)?;
        let timeout_duration = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), timeout_ms = self.cfg.timeout_ms, "sending request");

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

    fn parse_response(status: StatusCode, body: Bytes) -> Result<UniversalResponse, ProviderError> {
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

        // Parse OpenAI response into UniversalResponse via wire layer
        crate::wire::parse_openai_response(&body).map_err(|e| {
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

    async fn chat(&self, req: &UniversalRequest) -> Result<UniversalResponse, ProviderError> {
        // Serialize as OpenAI format for the provider.
        //
        // SAFETY NOTE: Retrying POST /chat/completions is not idempotent.
        // A retry after a timeout may cause the provider to process the request
        // twice, resulting in duplicate LLM calls and double billing on the
        // provider side. This is a known tradeoff — the alternative (no retries)
        // causes user-visible failures on transient 5xx errors, which is worse
        // for the majority of use cases. Callers who need exactly-once semantics
        // should set max_retries=0.
        let body = crate::wire::to_openai_request_body(req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        for attempt in 0..=self.cfg.max_retries {
            if attempt > 0 {
                let delay = self.retry_delay(attempt - 1);
                debug_!(attempt, delay_ms = delay.as_millis(), "retrying request");
                tokio::time::sleep(delay).await;
            }

            match self.do_request(body.clone()).await {
                Ok((status, resp_body)) => {
                    if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                        warn_!(status = %status, attempt, "retryable error");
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
                    warn_!(attempt, "request timeout, retrying");
                    last_err = ProviderError::Timeout;
                    continue;
                }
                Err(e) => {
                    // Connection errors are retryable
                    if matches!(&e, ProviderError::Request(_)) && attempt < self.cfg.max_retries {
                        warn_!(attempt, error = %e, "connection error, retrying");
                        last_err = e;
                        continue;
                    }
                    return Err(e);
                }
            }
        }

        Err(last_err)
    }

    async fn chat_stream(&self, req: &UniversalRequest) -> Result<ChatStream, ProviderError> {
        let mut stream_req = req.clone();
        stream_req.stream = true;

        let body = crate::wire::to_openai_request_body(&stream_req)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        // Only timeout on connection, not on streaming reads
        let connect_timeout = Duration::from_millis(self.cfg.timeout_ms);

        debug_!(uri = %self.endpoint(), "sending stream request");

        // Retry connection phase only — once streaming starts, do not retry
        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        let resp = 'retry: {
            for attempt in 0..=self.cfg.max_retries {
                if attempt > 0 {
                    let delay = self.retry_delay(attempt - 1);
                    debug_!(
                        attempt,
                        delay_ms = delay.as_millis(),
                        "retrying stream connection"
                    );
                    tokio::time::sleep(delay).await;
                }

                let request = match self.build_request(body.clone()) {
                    Ok(r) => r,
                    Err(e) => return Err(e),
                };

                match timeout(connect_timeout, self.client.request(request)).await {
                    Ok(Ok(r)) => {
                        let status = r.status();
                        if Self::is_retryable(status) && attempt < self.cfg.max_retries {
                            warn_!(status = %status, attempt, "retryable stream connection error");
                            last_err = ProviderError::Request(format!("status {}", status));
                            continue;
                        }
                        break 'retry r;
                    }
                    Ok(Err(e)) if attempt < self.cfg.max_retries => {
                        warn_!(attempt, error = %e, "stream connection error, retrying");
                        last_err = ProviderError::Request(e.to_string());
                        continue;
                    }
                    Ok(Err(e)) => return Err(ProviderError::Request(e.to_string())),
                    Err(_) if attempt < self.cfg.max_retries => {
                        warn_!(attempt, "stream connection timeout, retrying");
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

        let stream = resp
            .into_body()
            .into_data_stream()
            .map(|result| result.map_err(|e| ProviderError::Request(e.to_string())));

        Ok(Box::pin(stream))
    }
}
