//! Decryption service implementation.
//!
//! Provides secure decryption and proxy forwarding for Provider API keys.
//! In proxy mode, plaintext keys NEVER leave this process.

use crate::config::EncryptionConfig;
use crate::proto::sidecar::{
    decryption_service_server::DecryptionService, DecryptRequest, DecryptResponse,
    ForwardRequestInput, ForwardRequestOutput, HealthCheckRequest, HealthCheckResponse,
    PrepareRequestInput, PrepareRequestOutput, StreamChunk,
};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use futures_util::StreamExt;
use reqwest::Client;
use secrecy::zeroize::{Zeroize, Zeroizing};
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::{Request, Response, Status};
use tracing::{debug, error, info, warn};

/// Decryption service implementation.
///
/// Supports two modes:
/// 1. Legacy mode: decrypt and return plaintext key (less secure)
/// 2. Proxy mode: forward request with decrypted key (most secure)
pub struct DecryptionServiceImpl {
    /// Master encryption key.
    master_key: Arc<SecretKey>,
    /// HTTP client for proxy mode.
    http_client: Client,
    /// Service start time.
    start_time: Instant,
    /// DEK strategy (reserved for future use).
    _dek_strategy: String,
    /// Default request timeout.
    default_timeout: Duration,
}

/// Wrapper for the master key with zeroization on drop.
struct SecretKey {
    key: [u8; 32],
}

impl SecretKey {
    fn new(key: [u8; 32]) -> Self {
        Self { key }
    }
}

impl Drop for SecretKey {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

impl DecryptionServiceImpl {
    /// Create a new decryption service with the given configuration.
    pub async fn new(config: &EncryptionConfig) -> Result<Self, Box<dyn std::error::Error>> {
        let master_key = Self::load_master_key(config).await?;

        // Create HTTP client for proxy mode with reasonable defaults
        let http_client = Client::builder()
            .timeout(Duration::from_secs(120))
            .connect_timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(10)
            .build()?;

        info!(
            key_source = %config.key_source,
            dek_strategy = %config.dek_strategy,
            "Decryption service initialized with proxy support"
        );

        Ok(Self {
            master_key: Arc::new(SecretKey::new(master_key)),
            http_client,
            start_time: Instant::now(),
            _dek_strategy: config.dek_strategy.clone(),
            default_timeout: Duration::from_secs(30),
        })
    }

    /// Load the master key from the configured source.
    async fn load_master_key(
        config: &EncryptionConfig,
    ) -> Result<[u8; 32], Box<dyn std::error::Error>> {
        match config.key_source.as_str() {
            "env" => {
                let key_hex = std::env::var(&config.key_env_var)
                    .map_err(|_| format!("Environment variable {} not set", config.key_env_var))?;
                Self::parse_key_hex(&key_hex)
            }
            "file" => {
                let path = config
                    .key_file_path
                    .as_ref()
                    .ok_or("key_file_path not configured")?;
                let key_hex = tokio::fs::read_to_string(path).await?;
                Self::parse_key_hex(key_hex.trim())
            }
            _ => Err(format!(
                "Unknown key source: {}. Supported sources: 'env', 'file'",
                config.key_source
            )
            .into()),
        }
    }

    /// Parse a hex-encoded key.
    fn parse_key_hex(key_hex: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> {
        let key_bytes = hex::decode(key_hex)?;
        if key_bytes.len() != 32 {
            return Err(format!(
                "Invalid key length: expected 32 bytes, got {}",
                key_bytes.len()
            )
            .into());
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&key_bytes);
        Ok(key)
    }

    /// Decrypt a ciphertext using AES-256-GCM.
    fn decrypt(&self, ciphertext: &[u8], nonce: &[u8; 12]) -> Result<Vec<u8>, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.master_key.key).map_err(|e| e.to_string())?;

        let nonce = Nonce::from_slice(nonce);

        cipher
            .decrypt(nonce, ciphertext)
            .map_err(|e| format!("Decryption failed: {}", e))
    }

    /// Get uptime in seconds.
    fn uptime_seconds(&self) -> i64 {
        self.start_time.elapsed().as_secs() as i64
    }

    /// Decrypt an API key from encrypted data.
    ///
    /// This is an internal helper used by both legacy and proxy modes.
    /// Returns a `Zeroizing<String>` that will be securely zeroed when dropped.
    #[allow(clippy::result_large_err)]
    fn decrypt_api_key(
        &self,
        encrypted_key: &str,
        key_nonce: &str,
    ) -> Result<Zeroizing<String>, Status> {
        // Parse the encrypted key (hex-encoded ciphertext)
        let ciphertext = hex::decode(encrypted_key)
            .map_err(|e| Status::invalid_argument(format!("Invalid ciphertext hex: {}", e)))?;

        // Parse the nonce (base64-encoded)
        let nonce_bytes = STANDARD
            .decode(key_nonce)
            .map_err(|e| Status::invalid_argument(format!("Invalid nonce base64: {}", e)))?;

        if nonce_bytes.len() != 12 {
            return Err(Status::invalid_argument(format!(
                "Invalid nonce length: expected 12, got {}",
                nonce_bytes.len()
            )));
        }

        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&nonce_bytes);

        // Decrypt
        let mut plaintext = self
            .decrypt(&ciphertext, &nonce)
            .map_err(|e| Status::internal(format!("Decryption failed: {}", e)))?;

        let api_key = String::from_utf8(plaintext.clone())
            .map_err(|e| Status::internal(format!("Decrypted data is not valid UTF-8: {}", e)))?;

        // Zeroize the plaintext bytes
        plaintext.zeroize();

        Ok(Zeroizing::new(api_key))
    }
}

#[tonic::async_trait]
impl DecryptionService for DecryptionServiceImpl {
    async fn decrypt_provider_key(
        &self,
        request: Request<DecryptRequest>,
    ) -> Result<Response<DecryptResponse>, Status> {
        let req = request.into_inner();

        debug!(
            key_id = %req.key_id,
            org_id = ?req.organization_id,
            "Decrypting provider key"
        );

        // Parse the encrypted key (hex-encoded ciphertext)
        let ciphertext = hex::decode(&req.encrypted_key).map_err(|e| {
            warn!(key_id = %req.key_id, error = %e, "Invalid ciphertext hex");
            Status::invalid_argument(format!("Invalid ciphertext: {}", e))
        })?;

        // Parse the nonce (base64-encoded)
        let nonce_bytes = STANDARD.decode(&req.key_nonce).map_err(|e| {
            warn!(key_id = %req.key_id, error = %e, "Invalid nonce base64");
            Status::invalid_argument(format!("Invalid nonce: {}", e))
        })?;

        if nonce_bytes.len() != 12 {
            warn!(
                key_id = %req.key_id,
                nonce_len = nonce_bytes.len(),
                "Invalid nonce length"
            );
            return Err(Status::invalid_argument(format!(
                "Invalid nonce length: expected 12, got {}",
                nonce_bytes.len()
            )));
        }

        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&nonce_bytes);

        // Decrypt
        match self.decrypt(&ciphertext, &nonce) {
            Ok(plaintext) => {
                let api_key = String::from_utf8(plaintext).map_err(|e| {
                    error!(key_id = %req.key_id, error = %e, "Decrypted data is not valid UTF-8");
                    Status::internal("Decrypted data is not valid UTF-8")
                })?;

                info!(
                    key_id = %req.key_id,
                    org_id = ?req.organization_id,
                    "Provider key decrypted successfully"
                );

                Ok(Response::new(DecryptResponse {
                    api_key,
                    success: true,
                    error: None,
                }))
            }
            Err(e) => {
                error!(key_id = %req.key_id, error = %e, "Decryption failed");
                Ok(Response::new(DecryptResponse {
                    api_key: String::new(),
                    success: false,
                    error: Some(e),
                }))
            }
        }
    }

    async fn prepare_request(
        &self,
        request: Request<PrepareRequestInput>,
    ) -> Result<Response<PrepareRequestOutput>, Status> {
        let req = request.into_inner();

        debug!(
            key_id = %req.key_id,
            endpoint = %req.endpoint_url,
            "Preparing request with decrypted key"
        );

        // Parse the encrypted key
        let ciphertext = hex::decode(&req.encrypted_key)
            .map_err(|e| Status::invalid_argument(format!("Invalid ciphertext: {}", e)))?;

        let nonce_bytes = STANDARD
            .decode(&req.key_nonce)
            .map_err(|e| Status::invalid_argument(format!("Invalid nonce: {}", e)))?;

        if nonce_bytes.len() != 12 {
            return Err(Status::invalid_argument("Invalid nonce length"));
        }

        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&nonce_bytes);

        // Decrypt
        match self.decrypt(&ciphertext, &nonce) {
            Ok(mut plaintext) => {
                let api_key = String::from_utf8(plaintext.clone())
                    .map_err(|_| Status::internal("Decrypted data is not valid UTF-8"))?;

                // Zeroize plaintext bytes immediately
                plaintext.zeroize();

                // Build Authorization header with zeroizing wrapper
                let api_key = Zeroizing::new(api_key);
                let auth_header = format!("Bearer {}", api_key.as_str());

                // api_key (Zeroizing<String>) will be securely zeroed when dropped here

                info!(
                    key_id = %req.key_id,
                    endpoint = %req.endpoint_url,
                    "Request prepared successfully"
                );

                Ok(Response::new(PrepareRequestOutput {
                    success: true,
                    error: None,
                    authorization_header: auth_header,
                }))
            }
            Err(e) => {
                error!(key_id = %req.key_id, error = %e, "Failed to prepare request");
                Ok(Response::new(PrepareRequestOutput {
                    success: false,
                    error: Some(e),
                    authorization_header: String::new(),
                }))
            }
        }
    }

    async fn health_check(
        &self,
        _request: Request<HealthCheckRequest>,
    ) -> Result<Response<HealthCheckResponse>, Status> {
        Ok(Response::new(HealthCheckResponse {
            status: "healthy".to_string(),
            uptime_seconds: self.uptime_seconds(),
            key_loaded: true,
        }))
    }

    /// Forward a request to a provider with decrypted credentials.
    ///
    /// This is the MOST SECURE method:
    /// - Plaintext API key NEVER leaves this process
    /// - Gateway only sees encrypted data and final response
    async fn forward_request(
        &self,
        request: Request<ForwardRequestInput>,
    ) -> Result<Response<ForwardRequestOutput>, Status> {
        let req = request.into_inner();
        let start = Instant::now();

        debug!(
            key_id = %req.key_id,
            endpoint = %req.endpoint_url,
            method = %req.method,
            is_streaming = ?req.is_streaming,
            "Forwarding request via proxy mode"
        );

        // 1. Decrypt the API key (stays in this process only)
        // The key is wrapped in Zeroizing<String> and will be securely zeroed when dropped
        let api_key = match self.decrypt_api_key(&req.encrypted_key, &req.key_nonce) {
            Ok(key) => key,
            Err(status) => {
                error!(key_id = %req.key_id, "Failed to decrypt API key for forward");
                return Ok(Response::new(ForwardRequestOutput {
                    success: false,
                    error: Some(status.message().to_string()),
                    status_code: 0,
                    headers: HashMap::new(),
                    body: Vec::new(),
                }));
            }
        };

        // 2. Build HTTP request with decrypted Authorization header
        // The auth_header will be zeroized when it goes out of scope
        let method = req
            .method
            .parse::<reqwest::Method>()
            .map_err(|e| Status::invalid_argument(format!("Invalid HTTP method: {}", e)))?;

        let timeout = req
            .timeout_ms
            .map(|ms| Duration::from_millis(ms as u64))
            .unwrap_or(self.default_timeout);

        // Build Authorization header - reqwest will copy this into its internal buffer
        let auth_header = Zeroizing::new(format!("Bearer {}", api_key.as_str()));

        let mut http_request = self
            .http_client
            .request(method, &req.endpoint_url)
            .timeout(timeout)
            .header("Authorization", auth_header.as_str())
            .body(req.body.clone());

        // Add custom headers (excluding Authorization which we set above)
        for (key, value) in &req.headers {
            if key.to_lowercase() != "authorization" {
                http_request = http_request.header(key, value);
            }
        }

        // 3. Forward to provider
        let response = match http_request.send().await {
            Ok(resp) => resp,
            Err(e) => {
                let error_msg = if e.is_timeout() {
                    "Request timeout"
                } else if e.is_connect() {
                    "Connection failed"
                } else {
                    "Request failed"
                };

                error!(
                    key_id = %req.key_id,
                    endpoint = %req.endpoint_url,
                    error = %e,
                    "Forward request failed"
                );

                return Ok(Response::new(ForwardRequestOutput {
                    success: false,
                    error: Some(format!("{}: {}", error_msg, e)),
                    status_code: 0,
                    headers: HashMap::new(),
                    body: Vec::new(),
                }));
            }
        };

        // 4. Extract response
        let status_code = response.status().as_u16() as i32;
        let mut headers = HashMap::new();
        for (key, value) in response.headers() {
            if let Ok(v) = value.to_str() {
                headers.insert(key.as_str().to_string(), v.to_string());
            }
        }

        let body = response
            .bytes()
            .await
            .map_err(|e| Status::internal(format!("Failed to read response body: {}", e)))?;

        let elapsed_ms = start.elapsed().as_millis();

        info!(
            key_id = %req.key_id,
            endpoint = %req.endpoint_url,
            status_code = status_code,
            response_size = body.len(),
            elapsed_ms = elapsed_ms,
            "Forward request completed"
        );

        // api_key and auth_header are Zeroizing<String> and will be securely
        // zeroed when they go out of scope here

        Ok(Response::new(ForwardRequestOutput {
            success: true,
            error: None,
            status_code,
            headers,
            body: body.to_vec(),
        }))
    }

    /// Forward a streaming request to a provider with decrypted credentials.
    ///
    /// Returns a stream of SSE chunks from the provider.
    /// Plaintext API key NEVER leaves this process.
    type ForwardStreamRequestStream =
        Pin<Box<dyn tokio_stream::Stream<Item = Result<StreamChunk, Status>> + Send>>;

    async fn forward_stream_request(
        &self,
        request: Request<ForwardRequestInput>,
    ) -> Result<Response<Self::ForwardStreamRequestStream>, Status> {
        let req = request.into_inner();

        debug!(
            key_id = %req.key_id,
            endpoint = %req.endpoint_url,
            method = %req.method,
            "Forwarding streaming request via proxy mode"
        );

        // 1. Decrypt the API key (wrapped in Zeroizing for secure cleanup)
        let api_key = self.decrypt_api_key(&req.encrypted_key, &req.key_nonce)?;

        // 2. Build HTTP request with zeroizing Authorization header
        let method = req
            .method
            .parse::<reqwest::Method>()
            .map_err(|e| Status::invalid_argument(format!("Invalid HTTP method: {}", e)))?;

        let timeout = req
            .timeout_ms
            .map(|ms| Duration::from_millis(ms as u64))
            .unwrap_or(Duration::from_secs(120)); // Longer timeout for streaming

        let auth_header = Zeroizing::new(format!("Bearer {}", api_key.as_str()));

        let mut http_request = self
            .http_client
            .request(method, &req.endpoint_url)
            .timeout(timeout)
            .header("Authorization", auth_header.as_str());

        // Add custom headers
        for (key, value) in &req.headers {
            if key.to_lowercase() != "authorization" {
                http_request = http_request.header(key, value);
            }
        }

        // Add body
        http_request = http_request.body(req.body.clone());

        // 3. Send request and get streaming response
        let response = http_request.send().await.map_err(|e| {
            error!(
                key_id = %req.key_id,
                endpoint = %req.endpoint_url,
                error = %e,
                "Forward streaming request failed"
            );
            if e.is_timeout() {
                Status::deadline_exceeded("Request timeout")
            } else if e.is_connect() {
                Status::unavailable("Connection failed")
            } else {
                Status::internal(format!("Request failed: {}", e))
            }
        })?;

        let status_code = response.status();
        if !status_code.is_success() {
            // For non-success, return appropriate gRPC error
            // This allows the Gateway to distinguish error types
            let body = response.bytes().await.unwrap_or_default();
            let error_msg = String::from_utf8_lossy(&body).to_string();

            warn!(
                key_id = %req.key_id,
                endpoint = %req.endpoint_url,
                status_code = %status_code,
                "Provider returned error for streaming request"
            );

            // Map HTTP status to appropriate gRPC status
            let grpc_status = match status_code.as_u16() {
                401 | 403 => Status::unauthenticated(format!(
                    "AUTH_ERROR:{}:{}",
                    status_code.as_u16(),
                    error_msg
                )),
                429 => Status::resource_exhausted(format!(
                    "RATE_LIMITED:{}:{}",
                    status_code.as_u16(),
                    error_msg
                )),
                502..=504 => Status::unavailable(format!(
                    "UNAVAILABLE:{}:{}",
                    status_code.as_u16(),
                    error_msg
                )),
                _ => Status::internal(format!(
                    "PROVIDER_ERROR:{}:{}",
                    status_code.as_u16(),
                    error_msg
                )),
            };

            return Err(grpc_status);
        }

        info!(
            key_id = %req.key_id,
            endpoint = %req.endpoint_url,
            "Streaming response started"
        );

        // 4. Create channel for streaming chunks
        let (tx, rx) = mpsc::channel::<Result<StreamChunk, Status>>(32);
        let key_id = req.key_id.clone();
        let endpoint = req.endpoint_url.clone();

        // Spawn task to read streaming response and forward chunks
        tokio::spawn(async move {
            let mut byte_stream = response.bytes_stream();
            let mut chunk_count = 0u64;
            let mut total_bytes = 0usize;

            while let Some(chunk_result) = byte_stream.next().await {
                match chunk_result {
                    Ok(chunk) => {
                        chunk_count += 1;
                        total_bytes += chunk.len();

                        let stream_chunk = StreamChunk {
                            data: chunk.to_vec(),
                            is_final: false,
                            error: None,
                        };

                        if tx.send(Ok(stream_chunk)).await.is_err() {
                            // Receiver dropped, client disconnected
                            debug!(
                                key_id = %key_id,
                                "Stream receiver dropped, client likely disconnected"
                            );
                            break;
                        }
                    }
                    Err(e) => {
                        error!(
                            key_id = %key_id,
                            error = %e,
                            "Error reading stream chunk"
                        );
                        let _ = tx
                            .send(Ok(StreamChunk {
                                data: Vec::new(),
                                is_final: true,
                                error: Some(format!("Stream error: {}", e)),
                            }))
                            .await;
                        break;
                    }
                }
            }

            // Send final chunk
            let _ = tx
                .send(Ok(StreamChunk {
                    data: Vec::new(),
                    is_final: true,
                    error: None,
                }))
                .await;

            info!(
                key_id = %key_id,
                endpoint = %endpoint,
                chunk_count = chunk_count,
                total_bytes = total_bytes,
                "Streaming response completed"
            );
        });

        Ok(Response::new(Box::pin(ReceiverStream::new(rx))))
    }
}
