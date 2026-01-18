//! Sidecar gRPC client implementation.

use super::proto::sidecar::{
    decryption_service_client::DecryptionServiceClient, DecryptRequest, ForwardRequestInput,
    HealthCheckRequest,
};
use bytes::Bytes;
use futures::StreamExt;
use orthic_telemetry::{debug_, info_, warn_};
use secrecy::SecretString;
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::RwLock;
use tonic::transport::{Channel, Endpoint, Uri};

/// Error type for Sidecar operations.
#[derive(Debug, Error)]
pub enum SidecarError {
    #[error("connection failed: {0}")]
    Connection(String),

    #[error("decryption failed: {0}")]
    Decryption(String),

    #[error("forward failed: {0}")]
    Forward(String),

    #[error("sidecar unhealthy: {0}")]
    Unhealthy(String),

    #[error("sidecar not configured")]
    NotConfigured,
}

/// Response from a forwarded request via Sidecar proxy.
pub struct ForwardResponse {
    /// HTTP status code from the provider
    pub status_code: u16,
    /// Response headers
    pub headers: HashMap<String, String>,
    /// Response body
    pub body: Bytes,
}

/// Stream of chunks from a streaming forwarded request.
pub type ForwardStream = Pin<Box<dyn futures::Stream<Item = Result<Bytes, SidecarError>> + Send>>;

/// Sidecar client configuration.
#[derive(Debug, Clone)]
pub struct SidecarConfig {
    /// Sidecar address (e.g., "unix:///var/run/decryption-sidecar.sock" or "http://127.0.0.1:50051").
    pub address: String,
    /// Connection timeout.
    pub connect_timeout: Duration,
    /// Request timeout.
    pub request_timeout: Duration,
    /// Enable health checks.
    pub health_check_enabled: bool,
    /// Health check interval.
    pub health_check_interval: Duration,
}

impl Default for SidecarConfig {
    fn default() -> Self {
        Self {
            address: "unix:///var/run/decryption-sidecar.sock".to_string(),
            connect_timeout: Duration::from_secs(5),
            request_timeout: Duration::from_secs(10),
            health_check_enabled: true,
            health_check_interval: Duration::from_secs(30),
        }
    }
}

/// Sidecar client for decrypting Provider Keys.
///
/// Manages connection to the Decryption Sidecar and provides
/// methods for decrypting API keys.
pub struct SidecarClient {
    config: SidecarConfig,
    client: RwLock<Option<DecryptionServiceClient<Channel>>>,
    healthy: AtomicBool,
    last_health_check: AtomicU64,
    connect_attempts: AtomicU64,
}

impl SidecarClient {
    /// Create a new Sidecar client.
    pub fn new(config: SidecarConfig) -> Self {
        Self {
            config,
            client: RwLock::new(None),
            healthy: AtomicBool::new(false),
            last_health_check: AtomicU64::new(0),
            connect_attempts: AtomicU64::new(0),
        }
    }

    /// Connect to the Sidecar.
    pub async fn connect(&self) -> Result<(), SidecarError> {
        let attempts = self.connect_attempts.fetch_add(1, Ordering::Relaxed);

        info_!(
            address = %self.config.address,
            attempt = attempts + 1,
            "connecting to decryption sidecar"
        );

        let channel = self.create_channel().await?;
        let client = DecryptionServiceClient::new(channel);

        // Store the client
        let mut guard = self.client.write().await;
        *guard = Some(client);
        self.healthy.store(true, Ordering::SeqCst);

        info_!(
            address = %self.config.address,
            "connected to decryption sidecar"
        );

        Ok(())
    }

    /// Create the gRPC channel.
    async fn create_channel(&self) -> Result<Channel, SidecarError> {
        let address = &self.config.address;

        if address.starts_with("unix://") {
            self.create_unix_channel(address).await
        } else {
            self.create_tcp_channel(address).await
        }
    }

    /// Create a channel for Unix domain socket.
    #[cfg(unix)]
    async fn create_unix_channel(&self, address: &str) -> Result<Channel, SidecarError> {
        use tokio::net::UnixStream;
        use tonic::transport::Endpoint;
        use tower::service_fn;

        let socket_path = address.strip_prefix("unix://").unwrap_or(address);
        let socket_path = socket_path.to_string();

        // Create endpoint with dummy URI (required by tonic)
        let endpoint = Endpoint::try_from("http://[::]:50051")
            .map_err(|e| SidecarError::Connection(e.to_string()))?
            .connect_timeout(self.config.connect_timeout);

        let channel = endpoint
            .connect_with_connector(service_fn(move |_: Uri| {
                let path = socket_path.clone();
                async move {
                    UnixStream::connect(path)
                        .await
                        .map(hyper_util::rt::TokioIo::new)
                }
            }))
            .await
            .map_err(|e| SidecarError::Connection(format!("unix socket connect failed: {}", e)))?;

        Ok(channel)
    }

    #[cfg(not(unix))]
    async fn create_unix_channel(&self, _address: &str) -> Result<Channel, SidecarError> {
        Err(SidecarError::Connection(
            "Unix sockets not supported on this platform".into(),
        ))
    }

    /// Create a channel for TCP connection.
    async fn create_tcp_channel(&self, address: &str) -> Result<Channel, SidecarError> {
        let endpoint = Endpoint::try_from(address.to_string())
            .map_err(|e| SidecarError::Connection(e.to_string()))?
            .connect_timeout(self.config.connect_timeout)
            .timeout(self.config.request_timeout);

        endpoint
            .connect()
            .await
            .map_err(|e| SidecarError::Connection(e.to_string()))
    }

    /// Check if the client is connected and healthy.
    pub fn is_healthy(&self) -> bool {
        self.healthy.load(Ordering::SeqCst)
    }

    /// Decrypt a Provider Key.
    ///
    /// # Arguments
    /// * `key_id` - Provider Key ID for logging
    /// * `org_id` - Organization ID (for org-specific DEKs)
    /// * `encrypted_key` - Hex-encoded ciphertext
    /// * `key_nonce` - Base64-encoded nonce
    pub async fn decrypt_provider_key(
        &self,
        key_id: &str,
        org_id: Option<&str>,
        encrypted_key: &str,
        key_nonce: &str,
    ) -> Result<SecretString, SidecarError> {
        let guard = self.client.read().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| SidecarError::Connection("not connected".into()))?;

        let request = DecryptRequest {
            key_id: key_id.to_string(),
            organization_id: org_id.map(|s| s.to_string()),
            encrypted_key: encrypted_key.to_string(),
            key_nonce: key_nonce.to_string(),
        };

        debug_!(
            key_id = %key_id,
            org_id = ?org_id,
            "requesting key decryption from sidecar"
        );

        // Clone client to avoid holding the read lock during the request
        let mut client = client.clone();

        let response = client
            .decrypt_provider_key(request)
            .await
            .map_err(|e| {
                warn_!(
                    key_id = %key_id,
                    error = %e,
                    "sidecar decryption request failed"
                );
                SidecarError::Decryption(e.to_string())
            })?
            .into_inner();

        if !response.success {
            let error = response.error.unwrap_or_else(|| "unknown error".to_string());
            warn_!(
                key_id = %key_id,
                error = %error,
                "sidecar decryption failed"
            );
            return Err(SidecarError::Decryption(error));
        }

        debug_!(
            key_id = %key_id,
            "key decrypted successfully via sidecar"
        );

        Ok(SecretString::from(response.api_key))
    }

    /// Perform a health check.
    pub async fn health_check(&self) -> Result<bool, SidecarError> {
        let guard = self.client.read().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| SidecarError::Connection("not connected".into()))?;

        let mut client = client.clone();

        let response = client
            .health_check(HealthCheckRequest {})
            .await
            .map_err(|e| SidecarError::Unhealthy(e.to_string()))?
            .into_inner();

        let is_healthy = response.status == "healthy" && response.key_loaded;

        self.healthy.store(is_healthy, Ordering::SeqCst);
        self.last_health_check.store(
            Instant::now().elapsed().as_secs(),
            Ordering::Relaxed,
        );

        if !is_healthy {
            warn_!(
                status = %response.status,
                key_loaded = response.key_loaded,
                uptime = response.uptime_seconds,
                "sidecar health check: unhealthy"
            );
        } else {
            debug_!(
                status = %response.status,
                uptime = response.uptime_seconds,
                "sidecar health check: healthy"
            );
        }

        Ok(is_healthy)
    }

    /// Try to reconnect if not healthy.
    pub async fn ensure_connected(&self) -> Result<(), SidecarError> {
        if !self.is_healthy() {
            self.connect().await?;
        }
        Ok(())
    }

    /// Forward a non-streaming request via Sidecar proxy.
    ///
    /// This is the MOST SECURE method - plaintext API keys never leave the Sidecar process.
    ///
    /// # Arguments
    /// * `key_id` - Provider Key ID for logging
    /// * `org_id` - Organization ID (for org-specific DEKs)
    /// * `encrypted_key` - Hex-encoded ciphertext
    /// * `key_nonce` - Base64-encoded nonce
    /// * `endpoint_url` - Target URL (e.g., "https://api.openai.com/v1/chat/completions")
    /// * `headers` - Request headers (Authorization will be added by Sidecar)
    /// * `body` - Request body bytes
    /// * `timeout_ms` - Optional request timeout in milliseconds
    #[allow(clippy::too_many_arguments)]
    pub async fn forward_request(
        &self,
        key_id: &str,
        org_id: Option<&str>,
        encrypted_key: &str,
        key_nonce: &str,
        endpoint_url: &str,
        headers: HashMap<String, String>,
        body: Vec<u8>,
        timeout_ms: Option<i32>,
    ) -> Result<ForwardResponse, SidecarError> {
        let guard = self.client.read().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| SidecarError::Connection("not connected".into()))?;

        let request = ForwardRequestInput {
            key_id: key_id.to_string(),
            organization_id: org_id.map(|s| s.to_string()),
            encrypted_key: encrypted_key.to_string(),
            key_nonce: key_nonce.to_string(),
            endpoint_url: endpoint_url.to_string(),
            method: "POST".to_string(),
            headers,
            body,
            timeout_ms,
            is_streaming: Some(false),
        };

        debug_!(
            key_id = %key_id,
            endpoint = %endpoint_url,
            "forwarding request via sidecar proxy"
        );

        let mut client = client.clone();

        let response = client
            .forward_request(request)
            .await
            .map_err(|e| {
                warn_!(
                    key_id = %key_id,
                    error = %e,
                    "sidecar forward request failed"
                );
                SidecarError::Forward(e.to_string())
            })?
            .into_inner();

        if !response.success {
            let error = response.error.unwrap_or_else(|| "unknown error".to_string());
            warn_!(
                key_id = %key_id,
                error = %error,
                "sidecar forward failed"
            );
            return Err(SidecarError::Forward(error));
        }

        debug_!(
            key_id = %key_id,
            status_code = response.status_code,
            "request forwarded successfully via sidecar"
        );

        Ok(ForwardResponse {
            status_code: response.status_code as u16,
            headers: response.headers,
            body: Bytes::from(response.body),
        })
    }

    /// Forward a streaming request via Sidecar proxy.
    ///
    /// This is the MOST SECURE method for streaming - plaintext API keys never leave Sidecar.
    /// Returns a stream of SSE chunks from the provider.
    ///
    /// # Arguments
    /// * `key_id` - Provider Key ID for logging
    /// * `org_id` - Organization ID (for org-specific DEKs)
    /// * `encrypted_key` - Hex-encoded ciphertext
    /// * `key_nonce` - Base64-encoded nonce
    /// * `endpoint_url` - Target URL
    /// * `headers` - Request headers (Authorization will be added by Sidecar)
    /// * `body` - Request body bytes
    /// * `timeout_ms` - Optional request timeout in milliseconds
    #[allow(clippy::too_many_arguments)]
    pub async fn forward_stream_request(
        &self,
        key_id: &str,
        org_id: Option<&str>,
        encrypted_key: &str,
        key_nonce: &str,
        endpoint_url: &str,
        headers: HashMap<String, String>,
        body: Vec<u8>,
        timeout_ms: Option<i32>,
    ) -> Result<ForwardStream, SidecarError> {
        let guard = self.client.read().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| SidecarError::Connection("not connected".into()))?;

        let request = ForwardRequestInput {
            key_id: key_id.to_string(),
            organization_id: org_id.map(|s| s.to_string()),
            encrypted_key: encrypted_key.to_string(),
            key_nonce: key_nonce.to_string(),
            endpoint_url: endpoint_url.to_string(),
            method: "POST".to_string(),
            headers,
            body,
            timeout_ms,
            is_streaming: Some(true),
        };

        debug_!(
            key_id = %key_id,
            endpoint = %endpoint_url,
            "forwarding stream request via sidecar proxy"
        );

        let mut client = client.clone();
        let key_id_owned = key_id.to_string();

        let response = client
            .forward_stream_request(request)
            .await
            .map_err(|e| {
                warn_!(
                    key_id = %key_id_owned,
                    error = %e,
                    "sidecar forward stream request failed"
                );
                SidecarError::Forward(e.to_string())
            })?;

        debug_!(
            key_id = %key_id_owned,
            "stream connection established via sidecar"
        );

        // Convert gRPC stream to byte stream
        let stream = response.into_inner().map(move |result| {
            match result {
                Ok(chunk) => {
                    if let Some(error) = chunk.error {
                        warn_!(
                            key_id = %key_id_owned,
                            error = %error,
                            "stream chunk error"
                        );
                        Err(SidecarError::Forward(error))
                    } else {
                        Ok(Bytes::from(chunk.data))
                    }
                }
                Err(e) => {
                    warn_!(
                        key_id = %key_id_owned,
                        error = %e,
                        "stream receive error"
                    );
                    Err(SidecarError::Forward(e.to_string()))
                }
            }
        });

        Ok(Box::pin(stream))
    }
}

impl Clone for SidecarClient {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            client: RwLock::new(None),
            healthy: AtomicBool::new(false),
            last_health_check: AtomicU64::new(0),
            connect_attempts: AtomicU64::new(0),
        }
    }
}

/// Optional Sidecar wrapper for graceful degradation.
///
/// Allows the Gateway to operate without a Sidecar by falling back
/// to in-process decryption.
#[derive(Clone)]
pub struct OptionalSidecar {
    inner: Option<Arc<SidecarClient>>,
}

impl OptionalSidecar {
    /// Create with a Sidecar client.
    pub fn with_client(client: SidecarClient) -> Self {
        Self {
            inner: Some(Arc::new(client)),
        }
    }

    /// Create without a Sidecar (disabled).
    pub fn disabled() -> Self {
        Self { inner: None }
    }

    /// Check if Sidecar is enabled.
    pub fn is_enabled(&self) -> bool {
        self.inner.is_some()
    }

    /// Check if Sidecar is healthy.
    pub fn is_healthy(&self) -> bool {
        self.inner.as_ref().is_some_and(|c| c.is_healthy())
    }

    /// Get the inner client if available.
    pub fn client(&self) -> Option<&Arc<SidecarClient>> {
        self.inner.as_ref()
    }

    /// Decrypt a Provider Key via Sidecar.
    ///
    /// Returns None if Sidecar is not configured or unhealthy.
    pub async fn decrypt_provider_key(
        &self,
        key_id: &str,
        org_id: Option<&str>,
        encrypted_key: &str,
        key_nonce: &str,
    ) -> Option<Result<SecretString, SidecarError>> {
        let client = self.inner.as_ref()?;

        if !client.is_healthy() {
            debug_!(
                key_id = %key_id,
                "sidecar not healthy, skipping"
            );
            return None;
        }

        Some(
            client
                .decrypt_provider_key(key_id, org_id, encrypted_key, key_nonce)
                .await,
        )
    }

    /// Forward a non-streaming request via Sidecar proxy.
    ///
    /// Returns None if Sidecar is not configured or unhealthy.
    /// This is the MOST SECURE method - plaintext API keys never leave Sidecar.
    #[allow(clippy::too_many_arguments)]
    pub async fn forward_request(
        &self,
        key_id: &str,
        org_id: Option<&str>,
        encrypted_key: &str,
        key_nonce: &str,
        endpoint_url: &str,
        headers: HashMap<String, String>,
        body: Vec<u8>,
        timeout_ms: Option<i32>,
    ) -> Option<Result<ForwardResponse, SidecarError>> {
        let client = self.inner.as_ref()?;

        if !client.is_healthy() {
            debug_!(
                key_id = %key_id,
                "sidecar not healthy, skipping forward"
            );
            return None;
        }

        Some(
            client
                .forward_request(
                    key_id,
                    org_id,
                    encrypted_key,
                    key_nonce,
                    endpoint_url,
                    headers,
                    body,
                    timeout_ms,
                )
                .await,
        )
    }

    /// Forward a streaming request via Sidecar proxy.
    ///
    /// Returns None if Sidecar is not configured or unhealthy.
    /// This is the MOST SECURE method for streaming.
    #[allow(clippy::too_many_arguments)]
    pub async fn forward_stream_request(
        &self,
        key_id: &str,
        org_id: Option<&str>,
        encrypted_key: &str,
        key_nonce: &str,
        endpoint_url: &str,
        headers: HashMap<String, String>,
        body: Vec<u8>,
        timeout_ms: Option<i32>,
    ) -> Option<Result<ForwardStream, SidecarError>> {
        let client = self.inner.as_ref()?;

        if !client.is_healthy() {
            debug_!(
                key_id = %key_id,
                "sidecar not healthy, skipping stream forward"
            );
            return None;
        }

        Some(
            client
                .forward_stream_request(
                    key_id,
                    org_id,
                    encrypted_key,
                    key_nonce,
                    endpoint_url,
                    headers,
                    body,
                    timeout_ms,
                )
                .await,
        )
    }
}
