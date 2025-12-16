//! Dynamic request forwarder.
//!
//! Instead of using a static ProviderRegistry, this module dynamically
//! forwards requests based on provider info from the database (via RequestContext).
//!
//! Benefits:
//! - No restart required when providers are added/updated
//! - No need to register each provider type separately
//! - Supports any OpenAI-compatible API out of the box
//! - Only special providers (e.g., Anthropic native) need custom adapters
//!
//! API Key Resolution:
//! - For BYOK providers: api_key from database
//! - For platform providers: api_key from environment variable (e.g., OPENAI_API_KEY)

use airlock_providers::{ChatRequest, ChatResponse, ChatStream, ProviderError};
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_storage::Provider;
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

const DEFAULT_TIMEOUT_MS: u64 = 60000;
const RETRY_BASE_MS: u64 = 1000;
const RETRY_CAP_MS: u64 = 30000;
const MAX_RETRIES: u32 = 3;

/// Dynamic forwarder that creates requests on-the-fly based on provider config.
#[derive(Clone)]
pub struct DynamicForwarder {
    client: Arc<HttpClient>,
}

impl DynamicForwarder {
    pub fn new() -> Self {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .build();

        let client = Client::builder(TokioExecutor::new()).build(connector);

        Self {
            client: Arc::new(client),
        }
    }

    /// Forward a chat request using provider info from the database.
    ///
    /// # Arguments
    /// * `provider` - Provider info from database (via RequestContext)
    /// * `req` - The chat request (with model already set to actual model name)
    pub async fn chat(
        &self,
        provider: &Provider,
        req: &ChatRequest,
    ) -> Result<ChatResponse, ProviderError> {
        let endpoint = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );
        let body = serde_json::to_vec(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let mut last_err = ProviderError::Unavailable("no attempts made".into());

        for attempt in 0..=MAX_RETRIES {
            if attempt > 0 {
                let delay = Self::retry_delay(attempt - 1);
                debug_!(attempt, delay_ms = delay.as_millis(), "retrying request");
                tokio::time::sleep(delay).await;
            }

            match self.do_request(&endpoint, provider, body.clone()).await {
                Ok((status, resp_body)) => {
                    if Self::is_retryable(status) && attempt < MAX_RETRIES {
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
                Err(ProviderError::Timeout) if attempt < MAX_RETRIES => {
                    warn_!(attempt, "request timeout, retrying");
                    last_err = ProviderError::Timeout;
                    continue;
                }
                Err(e) => {
                    if matches!(&e, ProviderError::Request(_)) && attempt < MAX_RETRIES {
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

    /// Forward a streaming chat request.
    pub async fn chat_stream(
        &self,
        provider: &Provider,
        req: &ChatRequest,
    ) -> Result<ChatStream, ProviderError> {
        let endpoint = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );

        let mut stream_req = req.clone();
        stream_req.stream = true;

        let body =
            serde_json::to_vec(&stream_req).map_err(|e| ProviderError::Request(e.to_string()))?;
        let request = self.build_request(&endpoint, provider, body)?;

        let connect_timeout = Duration::from_secs(30);

        debug_!(uri = %endpoint, provider = %provider.name, "sending stream request");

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

        let stream = resp
            .into_body()
            .into_data_stream()
            .map(|result| result.map_err(|e| ProviderError::Request(e.to_string())));

        Ok(Box::pin(stream))
    }

    fn build_request(
        &self,
        endpoint: &str,
        provider: &Provider,
        body: Vec<u8>,
    ) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(endpoint)
            .header("content-type", "application/json");

        // Resolve API key: database first, then environment variable fallback
        let api_key = self.resolve_api_key(provider);
        if let Some(key) = api_key {
            builder = builder.header("authorization", format!("Bearer {}", key));
        }

        builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    /// Resolve API key for a provider.
    ///
    /// Priority:
    /// 1. api_key from database (for BYOK providers)
    /// 2. Environment variable based on provider_type (for platform providers)
    ///    - openai -> OPENAI_API_KEY
    ///    - anthropic -> ANTHROPIC_API_KEY
    ///    - Provider name (uppercase) + _API_KEY (e.g., DEEPSEEK_API_KEY)
    ///
    /// Security notes:
    /// - API keys are never logged in full
    /// - Only key source and prefix are logged for audit
    fn resolve_api_key(&self, provider: &Provider) -> Option<String> {
        // First try database
        if let Some(ref key) = provider.api_key {
            debug_!(
                provider_id = %provider.id,
                provider_name = %provider.name,
                source = "database",
                key_prefix = %Self::mask_key(key),
                "api key resolved"
            );
            return Some(key.clone());
        }

        // Fallback to environment variable for platform providers
        // Try provider_type first, then provider name
        let env_keys = [
            format!("{}_API_KEY", provider.provider_type.to_uppercase()),
            format!("{}_API_KEY", provider.name.to_uppercase().replace(' ', "_")),
        ];

        for env_key in &env_keys {
            if let Ok(key) = std::env::var(env_key) {
                debug_!(
                    provider_id = %provider.id,
                    provider_name = %provider.name,
                    source = "environment",
                    env_var = %env_key,
                    key_prefix = %Self::mask_key(&key),
                    "api key resolved"
                );
                return Some(key);
            }
        }

        warn_!(
            provider_id = %provider.id,
            provider_name = %provider.name,
            "no API key found in database or environment"
        );
        None
    }

    /// Mask API key for safe logging (show prefix only).
    fn mask_key(key: &str) -> String {
        if key.len() <= 8 {
            "****".to_string()
        } else {
            format!("{}****", &key[..8.min(key.len())])
        }
    }

    async fn do_request(
        &self,
        endpoint: &str,
        provider: &Provider,
        body: Vec<u8>,
    ) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request(endpoint, provider, body)?;
        let timeout_duration = Duration::from_millis(DEFAULT_TIMEOUT_MS);

        debug_!(
            uri = %endpoint,
            provider = %provider.name,
            timeout_ms = DEFAULT_TIMEOUT_MS,
            "sending request"
        );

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

    fn is_retryable(status: StatusCode) -> bool {
        status.is_server_error()
    }

    fn retry_delay(attempt: u32) -> Duration {
        let delay = RETRY_BASE_MS * 2u64.pow(attempt);
        Duration::from_millis(delay.min(RETRY_CAP_MS))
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

impl Default for DynamicForwarder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retry_delay() {
        assert_eq!(DynamicForwarder::retry_delay(0).as_millis(), 1000);
        assert_eq!(DynamicForwarder::retry_delay(1).as_millis(), 2000);
        assert_eq!(DynamicForwarder::retry_delay(2).as_millis(), 4000);
        assert_eq!(DynamicForwarder::retry_delay(10).as_millis(), 30000); // capped
    }
}
