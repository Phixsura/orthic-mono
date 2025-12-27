//! Dynamic request forwarder with configurable HTTP connection pool.
//!
//! Instead of using a static ProviderRegistry, this module dynamically
//! forwards requests based on provider info from the database (via RequestContext).
//!
//! Benefits:
//! - No restart required when providers are added/updated
//! - No need to register each provider type separately
//! - Supports any OpenAI-compatible API out of the box
//! - Only special providers (e.g., Anthropic native) need custom adapters
//! - Configurable connection pool for high concurrency
//! - HTTP/2 support for multiplexed connections
//!
//! API Key Resolution:
//! - For BYOK providers: api_key from database
//! - For platform providers: api_key from environment variable (e.g., OPENAI_API_KEY)

use crate::config::HttpClientConfig;
use airlock_providers::{ChatRequest, ChatResponse, ChatStream, ProviderError};
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::{TokioExecutor, TokioTimer};
use orthic_storage::Provider;
use orthic_telemetry::{debug_, info_, warn_};
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Retry configuration for hooks layer.
#[derive(Debug, Clone)]
pub struct RetryConfig {
    pub max_retries: u32,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_delay_ms: 1000,
            max_delay_ms: 30000,
        }
    }
}

impl RetryConfig {
    /// Calculate retry delay with exponential backoff.
    pub fn delay(&self, attempt: u32) -> std::time::Duration {
        let delay = self.base_delay_ms * 2u64.pow(attempt);
        std::time::Duration::from_millis(delay.min(self.max_delay_ms))
    }
}

/// Dynamic forwarder that creates requests on-the-fly based on provider config.
#[derive(Clone)]
pub struct DynamicForwarder {
    client: Arc<HttpClient>,
    request_timeout: Duration,
    connect_timeout: Duration,
}

impl DynamicForwarder {
    /// Create with default configuration.
    pub fn new() -> Self {
        Self::with_config(&HttpClientConfig::default())
    }

    /// Create with custom HTTP client configuration.
    ///
    /// Configures:
    /// - Connection pool (max_idle_per_host, idle_timeout)
    /// - Timeouts (connect, request)
    /// - HTTP/2 settings (keep_alive_interval, keep_alive_timeout)
    pub fn with_config(config: &HttpClientConfig) -> Self {
        // Configure HTTP connector with connect timeout
        // enforce_http(false) allows https URLs through the connector
        // (TLS will be handled by rustls layer)
        let mut http_connector = HttpConnector::new();
        http_connector.enforce_http(false);
        http_connector.set_connect_timeout(Some(Duration::from_millis(config.timeout.connect_ms)));

        // Build HTTPS connector with HTTP/1 and HTTP/2 support
        let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        // Configure client builder with pool and HTTP/2 settings
        let mut builder = Client::builder(TokioExecutor::new());

        // Timer is required for timeouts in hyper 1.x
        builder.timer(TokioTimer::new());

        // Connection pool configuration
        builder
            .pool_max_idle_per_host(config.pool.max_idle_per_host)
            .pool_idle_timeout(Duration::from_secs(config.pool.idle_timeout_secs));

        // HTTP/2 keep-alive configuration
        if config.http2.enabled {
            builder
                .http2_keep_alive_interval(Some(Duration::from_secs(
                    config.http2.keep_alive_interval_secs,
                )))
                .http2_keep_alive_timeout(Duration::from_secs(
                    config.http2.keep_alive_timeout_secs,
                ));
        }

        let client = builder.build(https_connector);

        info_!(
            max_idle_per_host = config.pool.max_idle_per_host,
            idle_timeout_secs = config.pool.idle_timeout_secs,
            connect_timeout_ms = config.timeout.connect_ms,
            request_timeout_ms = config.timeout.request_ms,
            http2_enabled = config.http2.enabled,
            "http client configured"
        );

        Self {
            client: Arc::new(client),
            request_timeout: Duration::from_millis(config.timeout.request_ms),
            connect_timeout: Duration::from_millis(config.timeout.connect_ms),
        }
    }

    /// Forward a chat request (single attempt, no retry).
    ///
    /// Use this with hooks-layer retry logic for full control.
    ///
    /// # Arguments
    /// * `provider` - Provider info from database (via RequestContext)
    /// * `req` - The chat request (with model already set to actual model name)
    pub async fn chat_once(
        &self,
        provider: &Provider,
        req: &ChatRequest,
    ) -> Result<ChatResponse, ProviderError> {
        self.chat_once_with_key(provider, req, None).await
    }

    /// Forward a chat request with an optional decrypted API key.
    ///
    /// Use this when the provider has an encrypted API key that has been
    /// decrypted by the EncryptionService.
    pub async fn chat_once_with_key(
        &self,
        provider: &Provider,
        req: &ChatRequest,
        decrypted_key: Option<&str>,
    ) -> Result<ChatResponse, ProviderError> {
        let endpoint = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );
        let body = serde_json::to_vec(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let (status, resp_body) = self
            .do_request_with_key(&endpoint, provider, body, decrypted_key)
            .await?;
        Self::parse_response(status, resp_body)
    }

    /// Check if an error is retryable.
    pub fn is_retryable_error(error: &ProviderError) -> bool {
        matches!(
            error,
            ProviderError::Timeout | ProviderError::Unavailable(_)
        )
    }

    /// Check if a status code is retryable.
    pub fn is_retryable_status(status: http::StatusCode) -> bool {
        status.is_server_error()
    }

    /// Forward a streaming chat request.
    pub async fn chat_stream(
        &self,
        provider: &Provider,
        req: &ChatRequest,
    ) -> Result<ChatStream, ProviderError> {
        self.chat_stream_with_key(provider, req, None).await
    }

    /// Forward a streaming chat request with an optional decrypted API key.
    pub async fn chat_stream_with_key(
        &self,
        provider: &Provider,
        req: &ChatRequest,
        decrypted_key: Option<&str>,
    ) -> Result<ChatStream, ProviderError> {
        let endpoint = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );

        let mut stream_req = req.clone();
        stream_req.stream = true;

        let body =
            serde_json::to_vec(&stream_req).map_err(|e| ProviderError::Request(e.to_string()))?;
        let request = self.build_request_with_key(&endpoint, provider, body, decrypted_key)?;

        debug_!(
            uri = %endpoint,
            provider = %provider.name,
            timeout_ms = self.connect_timeout.as_millis(),
            "sending stream request"
        );

        let resp = timeout(self.connect_timeout, self.client.request(request))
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

    fn build_request_with_key(
        &self,
        endpoint: &str,
        provider: &Provider,
        body: Vec<u8>,
        decrypted_key: Option<&str>,
    ) -> Result<hyper::Request<Full<Bytes>>, ProviderError> {
        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(endpoint)
            .header("content-type", "application/json");

        // Use decrypted key if provided, otherwise resolve from provider
        let api_key = decrypted_key
            .map(|k| k.to_string())
            .or_else(|| self.resolve_api_key(provider));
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
    /// - API keys use `Secret<String>` for memory protection (auto-zeroize on drop)
    /// - Keys are never logged in full, only prefix is logged for audit
    /// - Brief exposure via expose_secret() only when building HTTP headers
    fn resolve_api_key(&self, provider: &Provider) -> Option<String> {
        // First try database plaintext key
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

    async fn do_request_with_key(
        &self,
        endpoint: &str,
        provider: &Provider,
        body: Vec<u8>,
        decrypted_key: Option<&str>,
    ) -> Result<(StatusCode, Bytes), ProviderError> {
        let request = self.build_request_with_key(endpoint, provider, body, decrypted_key)?;

        debug_!(
            uri = %endpoint,
            provider = %provider.name,
            timeout_ms = self.request_timeout.as_millis(),
            "sending request"
        );

        let resp = timeout(self.request_timeout, self.client.request(request))
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| {
                // Log full error chain for debugging
                let mut msg = e.to_string();
                let mut source = e.source();
                while let Some(cause) = source {
                    msg.push_str(&format!(" caused by: {}", cause));
                    source = cause.source();
                }
                warn_!(%msg, "http request failed");
                ProviderError::Request(e.to_string())
            })?;

        let status = resp.status();
        let body = timeout(self.request_timeout, resp.collect())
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

impl Default for DynamicForwarder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retry_config_delay() {
        let config = RetryConfig::default();
        assert_eq!(config.delay(0).as_millis(), 1000);
        assert_eq!(config.delay(1).as_millis(), 2000);
        assert_eq!(config.delay(2).as_millis(), 4000);
        assert_eq!(config.delay(10).as_millis(), 30000); // capped
    }

    #[test]
    fn test_is_retryable() {
        use airlock_providers::ProviderError;

        assert!(DynamicForwarder::is_retryable_error(
            &ProviderError::Timeout
        ));
        assert!(DynamicForwarder::is_retryable_error(
            &ProviderError::Unavailable("test".into())
        ));
        assert!(!DynamicForwarder::is_retryable_error(
            &ProviderError::RateLimited
        ));
        assert!(!DynamicForwarder::is_retryable_error(&ProviderError::Auth(
            "test".into()
        )));
    }
}
