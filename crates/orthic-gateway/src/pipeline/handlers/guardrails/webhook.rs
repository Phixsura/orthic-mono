//! Webhook client for custom guardrail validation.

use crate::routing::CustomGuardrail;
use crate::utils::validate_external_url;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::debug_;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Internal webhook configuration built from CustomGuardrail.
#[derive(Debug, Clone)]
pub struct WebhookConfig {
    pub url: String,
    pub method: String,
    pub timeout_ms: u64,
    pub headers: HashMap<String, String>,
}

impl From<&CustomGuardrail> for WebhookConfig {
    fn from(guardrail: &CustomGuardrail) -> Self {
        Self {
            url: guardrail.endpoint.clone(),
            method: guardrail
                .method
                .clone()
                .unwrap_or_else(|| "POST".to_string()),
            timeout_ms: guardrail.timeout_ms.unwrap_or(5000) as u64,
            headers: guardrail.headers.clone().unwrap_or_default(),
        }
    }
}

/// Request body sent to webhook endpoints.
#[derive(Debug, Clone, Serialize)]
pub struct WebhookRequest {
    /// The content being validated.
    pub content: String,
    /// Type of check: "input" or "output".
    pub check_type: String,
    /// Log ID for correlation (34-char unique ID).
    pub logid: String,
    /// Route ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    /// Additional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

/// Response expected from webhook endpoints.
#[derive(Debug, Clone, Deserialize)]
pub struct WebhookResponse {
    /// Whether the content is allowed.
    #[serde(default = "default_true")]
    pub allowed: bool,
    /// Action to take if not allowed.
    #[serde(default)]
    pub action: Option<String>,
    /// Reason for rejection.
    #[serde(default)]
    pub reason: Option<String>,
    /// Findings/details.
    #[serde(default)]
    pub findings: Vec<WebhookFinding>,
}

fn default_true() -> bool {
    true
}

/// A finding returned by the webhook.
#[derive(Debug, Clone, Deserialize)]
pub struct WebhookFinding {
    /// Type of finding.
    #[serde(rename = "type", default)]
    pub finding_type: String,
    /// Category.
    #[serde(default)]
    pub category: String,
    /// Severity.
    #[serde(default)]
    pub severity: String,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
}

/// HTTP client for webhook calls.
#[derive(Clone)]
pub struct WebhookClient {
    client: Arc<HttpClient>,
}

impl WebhookClient {
    /// Create a new webhook client.
    ///
    /// Panics if native TLS roots cannot be loaded. In production, this should
    /// only happen if the system has no root certificates installed.
    pub fn new() -> Self {
        Self::try_new().expect("failed to create webhook client - check TLS root certificates")
    }

    /// Try to create a new webhook client, returning an error if TLS setup fails.
    pub fn try_new() -> Result<Self, WebhookError> {
        let mut http_connector = HttpConnector::new();
        http_connector.enforce_http(false);
        http_connector.set_connect_timeout(Some(Duration::from_secs(5)));

        let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .map_err(|e| {
                WebhookError::Config(format!("failed to load TLS root certificates: {}", e))
            })?
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        let client = Client::builder(TokioExecutor::new()).build(https_connector);

        Ok(Self {
            client: Arc::new(client),
        })
    }

    /// Call a webhook endpoint.
    pub async fn call(
        &self,
        config: &WebhookConfig,
        request: &WebhookRequest,
    ) -> Result<WebhookResponse, WebhookError> {
        // SECURITY: Validate URL to prevent SSRF attacks
        validate_external_url(&config.url)
            .map_err(|e| WebhookError::Config(format!("SSRF blocked: {}", e)))?;

        let body =
            serde_json::to_vec(request).map_err(|e| WebhookError::Serialize(e.to_string()))?;

        let timeout_duration = Duration::from_millis(config.timeout_ms);

        // Build request
        let mut builder = hyper::Request::builder()
            .method(config.method.as_str())
            .uri(&config.url)
            .header("content-type", "application/json");

        // Add custom headers with CRLF injection prevention
        // SECURITY (SEC-H001 fix): Validate header names and values to prevent HTTP header injection
        for (key, value) in &config.headers {
            // Validate header name - rejects invalid characters including CRLF
            let header_name = hyper::header::HeaderName::from_bytes(key.as_bytes())
                .map_err(|_| WebhookError::Config(format!("invalid header name: {}", key)))?;

            // Validate header value - rejects CRLF and other invalid characters
            let header_value = hyper::header::HeaderValue::from_str(value)
                .map_err(|_| WebhookError::Config(format!("invalid header value for {}", key)))?;

            builder = builder.header(header_name, header_value);
        }

        let http_request = builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| WebhookError::Request(e.to_string()))?;

        debug_!(
            url = %config.url,
            method = %config.method,
            timeout_ms = config.timeout_ms,
            "calling webhook"
        );

        // Send request with timeout
        let response = timeout(timeout_duration, self.client.request(http_request))
            .await
            .map_err(|_| WebhookError::Timeout)?
            .map_err(|e| WebhookError::Request(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .collect()
                .await
                .map_err(|e| WebhookError::Request(e.to_string()))?
                .to_bytes();
            return Err(WebhookError::HttpStatus(
                status.as_u16(),
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        // Parse response
        let body = response
            .collect()
            .await
            .map_err(|e| WebhookError::Request(e.to_string()))?
            .to_bytes();

        serde_json::from_slice(&body).map_err(|e| {
            WebhookError::Deserialize(format!("{}: {}", e, String::from_utf8_lossy(&body)))
        })
    }
}

impl Default for WebhookClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors that can occur during webhook calls.
#[derive(Debug, Clone)]
pub enum WebhookError {
    /// Configuration error (e.g., TLS setup failed).
    Config(String),
    /// Request serialization failed.
    Serialize(String),
    /// Request building or sending failed.
    Request(String),
    /// Request timed out.
    Timeout,
    /// Non-success HTTP status.
    HttpStatus(u16, String),
    /// Response deserialization failed.
    Deserialize(String),
}
