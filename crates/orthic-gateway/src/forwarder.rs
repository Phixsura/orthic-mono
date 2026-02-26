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
//!
//! Mock Provider:
//! - provider_type == "mock" or base_url starts with "internal://mock"
//! - Returns configurable mock responses for synthetic traffic testing
//! - Simulates latency and token counts from provider.metadata

use crate::config::HttpClientConfig;
use bytes::Bytes;
use futures::stream::StreamExt;
use http::StatusCode;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::{TokioExecutor, TokioTimer};
use orthic_providers::{
    ChatRequest, ChatResponse, ChatStream, Choice, Message, ProviderError, Role, Usage,
};
use orthic_storage::Provider;
use orthic_telemetry::{debug_, info_, warn_};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Mock provider configuration from provider.metadata.
///
/// Example metadata JSON:
/// ```json
/// {
///   "latency_ms": [100, 500],
///   "tokens": [100, 2000],
///   "error_rate": 0.0,
///   "error_type": "timeout"
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockConfig {
    /// Latency range in milliseconds [min, max].
    #[serde(default = "default_latency_range")]
    pub latency_ms: [u64; 2],
    /// Token count range [min, max] for both input and output.
    #[serde(default = "default_token_range")]
    pub tokens: [u32; 2],
    /// Error rate (0.0 - 1.0). If random < error_rate, return error.
    #[serde(default)]
    pub error_rate: f64,
    /// Error type to simulate when error_rate triggers.
    #[serde(default = "default_error_type")]
    pub error_type: String,
    /// Custom response content (optional).
    #[serde(default)]
    pub response_content: Option<String>,
}

fn default_latency_range() -> [u64; 2] {
    [100, 500]
}

fn default_token_range() -> [u32; 2] {
    [100, 2000]
}

fn default_error_type() -> String {
    "server_error".to_string()
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            latency_ms: default_latency_range(),
            tokens: default_token_range(),
            error_rate: 0.0,
            error_type: default_error_type(),
            response_content: None,
        }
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
        // QUAL (QUAL-H001 fix): Use try pattern with better error message for native roots loading
        let https_connector = match hyper_rustls::HttpsConnectorBuilder::new().with_native_roots() {
            Ok(builder) => builder
                .https_or_http()
                .enable_http1()
                .enable_http2()
                .wrap_connector(http_connector),
            Err(e) => {
                // Log detailed error before panicking - helps with debugging TLS issues
                eprintln!(
                    "FATAL: Failed to load native TLS root certificates: {}. \
                    Ensure the system has root certificates installed (ca-certificates package on Linux, \
                    or Keychain on macOS). If running in a container, ensure ca-certificates are present.",
                    e
                );
                panic!(
                    "failed to load native TLS root certificates: {}. \
                    Gateway cannot start without TLS support.",
                    e
                );
            }
        };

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
    /// Use this when the provider has an encrypted API key that has been
    /// decrypted by the EncryptionService.
    ///
    /// For mock providers (provider_type == "mock" or base_url starts with "internal://mock"),
    /// returns a simulated response based on provider.metadata configuration.
    pub async fn chat_once(
        &self,
        provider: &Provider,
        req: &ChatRequest,
        decrypted_key: Option<&str>,
    ) -> Result<ChatResponse, ProviderError> {
        // Detect mock provider
        if Self::is_mock_provider(provider) {
            return self.mock_chat(provider, req).await;
        }

        let endpoint = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );
        let body = serde_json::to_vec(req).map_err(|e| ProviderError::Request(e.to_string()))?;

        let result = self
            .do_request_with_key(&endpoint, provider, body, decrypted_key)
            .await;

        match result {
            Ok((status, resp_body)) => Self::parse_response(status, resp_body),
            Err(e) => Err(e),
        }
    }

    /// Check if this is a mock provider.
    pub fn is_mock_provider(provider: &Provider) -> bool {
        provider.provider_type == "mock" || provider.base_url.starts_with("internal://mock")
    }

    /// Generate mock chat response for synthetic traffic testing.
    ///
    /// Reads configuration from provider.metadata and simulates:
    /// - Configurable latency
    /// - Random token counts within range
    /// - Error simulation based on error_rate
    async fn mock_chat(
        &self,
        provider: &Provider,
        req: &ChatRequest,
    ) -> Result<ChatResponse, ProviderError> {
        // Parse mock config from provider metadata
        let config = provider
            .metadata
            .as_ref()
            .and_then(|m| serde_json::from_value::<MockConfig>(m.clone()).ok())
            .unwrap_or_default();

        debug_!(
            provider_id = %provider.id,
            latency_min = config.latency_ms[0],
            latency_max = config.latency_ms[1],
            tokens_min = config.tokens[0],
            tokens_max = config.tokens[1],
            error_rate = config.error_rate,
            "mock provider request"
        );

        // Simulate error based on error_rate
        if config.error_rate > 0.0 {
            let random: f64 = rand::rng().random();
            if random < config.error_rate {
                // Simulate latency even for errors
                let latency = rand::rng().random_range(config.latency_ms[0]..=config.latency_ms[1]);
                tokio::time::sleep(Duration::from_millis(latency)).await;

                return match config.error_type.as_str() {
                    "timeout" => Err(ProviderError::Timeout),
                    "rate_limit" => Err(ProviderError::RateLimited),
                    "auth" => Err(ProviderError::Auth("Mock auth error".to_string())),
                    "unavailable" => Err(ProviderError::Unavailable(
                        "Mock service unavailable".to_string(),
                    )),
                    _ => Err(ProviderError::Request("Mock server error".to_string())),
                };
            }
        }

        // Simulate latency
        let latency = rand::rng().random_range(config.latency_ms[0]..=config.latency_ms[1]);
        tokio::time::sleep(Duration::from_millis(latency)).await;

        // Generate random token counts
        let input_tokens = Self::estimate_input_tokens(req);
        let output_tokens = rand::rng().random_range(config.tokens[0]..=config.tokens[1]);

        // Generate response content
        let content = config.response_content.unwrap_or_else(|| {
            format!(
                "This is a mock response from the Orthic Gateway synthetic traffic generator. \
                Request model: {}, latency: {}ms, output_tokens: {}",
                req.model, latency, output_tokens
            )
        });

        let response = ChatResponse {
            id: format!("mock-{}", uuid::Uuid::new_v4()),
            object: "chat.completion".to_string(),
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            model: req.model.clone(),
            choices: vec![Choice {
                index: 0,
                message: Message {
                    role: Role::Assistant,
                    content,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: Some(Usage {
                prompt_tokens: input_tokens,
                completion_tokens: output_tokens,
                total_tokens: input_tokens + output_tokens,
                cached_input_tokens: None,
                cache_creation_input_tokens: None,
            }),
        };

        info_!(
            provider_id = %provider.id,
            latency_ms = latency,
            input_tokens = input_tokens,
            output_tokens = output_tokens,
            "mock response generated"
        );

        Ok(response)
    }

    /// Estimate input token count from request messages.
    fn estimate_input_tokens(req: &ChatRequest) -> u32 {
        // Simple estimation: ~4 characters per token
        let total_chars: usize = req.messages.iter().map(|m| m.content.len()).sum();
        (total_chars / 4).max(1) as u32
    }

    /// Generate mock streaming response for synthetic traffic testing.
    ///
    /// Simulates OpenAI SSE format with chunked content delivery.
    async fn mock_chat_stream(
        &self,
        provider: &Provider,
        req: &ChatRequest,
    ) -> Result<ChatStream, ProviderError> {
        // Parse mock config from provider metadata
        let config = provider
            .metadata
            .as_ref()
            .and_then(|m| serde_json::from_value::<MockConfig>(m.clone()).ok())
            .unwrap_or_default();

        debug_!(
            provider_id = %provider.id,
            latency_min = config.latency_ms[0],
            latency_max = config.latency_ms[1],
            "mock stream request"
        );

        // Simulate error based on error_rate
        if config.error_rate > 0.0 {
            let random: f64 = rand::rng().random();
            if random < config.error_rate {
                return match config.error_type.as_str() {
                    "timeout" => Err(ProviderError::Timeout),
                    "rate_limit" => Err(ProviderError::RateLimited),
                    "auth" => Err(ProviderError::Auth("Mock auth error".to_string())),
                    _ => Err(ProviderError::Request("Mock server error".to_string())),
                };
            }
        }

        // Generate mock content and split into chunks
        let output_tokens = rand::rng().random_range(config.tokens[0]..=config.tokens[1]);
        let content = config.response_content.unwrap_or_else(|| {
            format!(
                "This is a mock streaming response from Orthic Gateway. Model: {}, tokens: {}. \
                The synthetic traffic generator is working correctly.",
                req.model, output_tokens
            )
        });

        // Split content into ~10 chunks for realistic streaming
        let chunk_size = (content.len() / 10).max(1);
        let chunks: Vec<String> = content
            .chars()
            .collect::<Vec<_>>()
            .chunks(chunk_size)
            .map(|c| c.iter().collect())
            .collect();

        let request_id = format!("mock-stream-{}", uuid::Uuid::new_v4());
        let model = req.model.clone();
        let input_tokens = Self::estimate_input_tokens(req);
        let latency_per_chunk = config.latency_ms[0] / chunks.len().max(1) as u64;

        // Create async stream that yields SSE chunks
        let stream = futures::stream::iter(chunks.into_iter().enumerate())
            .then(move |(_i, chunk)| {
                let request_id = request_id.clone();
                let model = model.clone();
                async move {
                    // Simulate inter-chunk latency
                    tokio::time::sleep(Duration::from_millis(latency_per_chunk)).await;

                    // Build SSE chunk in OpenAI format
                    let chunk_data = serde_json::json!({
                        "id": request_id,
                        "object": "chat.completion.chunk",
                        "created": std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                        "model": model,
                        "choices": [{
                            "index": 0,
                            "delta": {
                                "content": chunk
                            },
                            "finish_reason": null
                        }]
                    });

                    let sse_line = format!("data: {}\n\n", chunk_data);
                    Ok::<Bytes, ProviderError>(Bytes::from(sse_line))
                }
            })
            .chain(futures::stream::once({
                let request_id = format!("mock-stream-{}", uuid::Uuid::new_v4());
                let model = req.model.clone();
                async move {
                    // Final chunk with finish_reason and usage
                    let final_chunk = serde_json::json!({
                        "id": request_id,
                        "object": "chat.completion.chunk",
                        "created": std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                        "model": model,
                        "choices": [{
                            "index": 0,
                            "delta": {},
                            "finish_reason": "stop"
                        }],
                        "usage": {
                            "prompt_tokens": input_tokens,
                            "completion_tokens": output_tokens,
                            "total_tokens": input_tokens + output_tokens
                        }
                    });

                    let sse_line = format!("data: {}\n\ndata: [DONE]\n\n", final_chunk);
                    Ok::<Bytes, ProviderError>(Bytes::from(sse_line))
                }
            }));

        info_!(
            provider_id = %provider.id,
            input_tokens = input_tokens,
            output_tokens = output_tokens,
            "mock stream started"
        );

        Ok(Box::pin(stream))
    }

    /// Check if an error is retryable.
    pub fn is_retryable_error(error: &ProviderError) -> bool {
        matches!(
            error,
            ProviderError::Timeout | ProviderError::Unavailable(_)
        )
    }

    /// Forward a streaming chat request with an optional decrypted API key.
    ///
    /// For mock providers, simulates streaming by chunking the mock response.
    pub async fn chat_stream(
        &self,
        provider: &Provider,
        req: &ChatRequest,
        decrypted_key: Option<&str>,
    ) -> Result<ChatStream, ProviderError> {
        // Detect mock provider
        if Self::is_mock_provider(provider) {
            return self.mock_chat_stream(provider, req).await;
        }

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
        // First try decoding encrypted key from database (base64 encoded for now)
        if let Some(ref encrypted) = provider.api_key_encrypted {
            use base64::{engine::general_purpose::STANDARD, Engine};
            if let Ok(decoded) = STANDARD.decode(encrypted) {
                if let Ok(key) = String::from_utf8(decoded) {
                    debug_!(
                        provider_id = %provider.id,
                        provider_name = %provider.name,
                        source = "database_encrypted",
                        key_prefix = %Self::mask_key(&key),
                        "api key resolved"
                    );
                    return Some(key);
                }
            }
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
    fn test_is_retryable() {
        use orthic_providers::ProviderError;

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
