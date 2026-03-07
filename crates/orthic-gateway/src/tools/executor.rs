//! HTTP webhook tool executor.
//!
//! Executes tool calls by sending HTTP requests to configured endpoints
//! and converting the responses into ToolResult content blocks.
//! Uses hyper (the gateway's existing HTTP stack) for outbound requests.

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_providers::{ContentBlock, ToolResultContent};
use orthic_route_protocol::{ToolConfig, ToolEndpoint};
use orthic_telemetry::{debug_, warn_};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Extracted tool call info from a ContentBlock::ToolUse.
#[derive(Debug, Clone)]
pub struct ToolCallInfo {
    pub id: String,
    pub name: String,
    pub input: Value,
}

/// Result of executing a single tool call.
#[derive(Debug, Clone)]
pub struct ToolExecutionResult {
    pub tool_use_id: String,
    pub content: String,
    pub is_error: bool,
    pub latency_ms: u64,
}

/// Webhook response format expected from tool endpoints.
#[derive(Debug, Deserialize)]
struct WebhookResponse {
    /// Tool output content.
    content: Option<String>,
    /// Whether the tool execution resulted in an error.
    #[serde(default)]
    is_error: bool,
}

/// Webhook request body sent to tool endpoints.
#[derive(Debug, Serialize)]
struct WebhookRequest {
    tool_use_id: String,
    name: String,
    input: Value,
}

/// Executes tool calls via HTTP webhooks.
pub struct ToolExecutor {
    client: Arc<HttpClient>,
}

impl ToolExecutor {
    /// Create a new ToolExecutor with a default HTTPS client.
    pub fn new() -> Self {
        let mut http_connector = HttpConnector::new();
        http_connector.enforce_http(false);
        http_connector.set_connect_timeout(Some(Duration::from_secs(5)));

        let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("failed to load native TLS roots for tool executor")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        let client = Client::builder(TokioExecutor::new()).build(https_connector);

        Self {
            client: Arc::new(client),
        }
    }

    /// Get a reference to the underlying HTTP client.
    pub(crate) fn client(&self) -> &Arc<HttpClient> {
        &self.client
    }

    /// Execute a single tool call against its configured endpoint.
    pub async fn execute_tool(
        &self,
        tool_call: &ToolCallInfo,
        endpoint: &ToolEndpoint,
        tool_timeout: Duration,
    ) -> ToolExecutionResult {
        let t0 = Instant::now();

        let body = WebhookRequest {
            tool_use_id: tool_call.id.clone(),
            name: tool_call.name.clone(),
            input: tool_call.input.clone(),
        };

        let body_bytes = match serde_json::to_vec(&body) {
            Ok(b) => b,
            Err(e) => {
                return ToolExecutionResult {
                    tool_use_id: tool_call.id.clone(),
                    content: format!("failed to serialize request: {}", e),
                    is_error: true,
                    latency_ms: t0.elapsed().as_millis() as u64,
                };
            }
        };

        // SSRF protection: reject private/reserved IPs and localhost
        if let Err(reason) = validate_endpoint_url(&endpoint.endpoint) {
            return ToolExecutionResult {
                tool_use_id: tool_call.id.clone(),
                content: format!("endpoint rejected: {}", reason),
                is_error: true,
                latency_ms: t0.elapsed().as_millis() as u64,
            };
        }

        debug_!(
            tool = %tool_call.name,
            endpoint = %endpoint.endpoint,
            "executing tool via webhook"
        );

        let mut builder = hyper::Request::builder()
            .method("POST")
            .uri(&endpoint.endpoint)
            .header("content-type", "application/json");

        // Add configured headers
        if let Some(ref headers) = endpoint.headers {
            for (k, v) in headers {
                builder = builder.header(k.as_str(), v.as_str());
            }
        }

        let request = match builder.body(Full::new(Bytes::from(body_bytes))) {
            Ok(r) => r,
            Err(e) => {
                return ToolExecutionResult {
                    tool_use_id: tool_call.id.clone(),
                    content: format!("failed to build request: {}", e),
                    is_error: true,
                    latency_ms: t0.elapsed().as_millis() as u64,
                };
            }
        };

        let result = timeout(tool_timeout, self.client.request(request)).await;
        let latency_ms = t0.elapsed().as_millis() as u64;

        match result {
            Ok(Ok(resp)) => {
                let status = resp.status();
                let limited_body =
                    http_body_util::Limited::new(resp.into_body(), MAX_TOOL_RESPONSE_BYTES as usize);
                match timeout(tool_timeout, limited_body.collect()).await {
                    Ok(Ok(collected)) => {
                        let resp_bytes = collected.to_bytes();
                        let text = String::from_utf8_lossy(&resp_bytes).to_string();

                        if !status.is_success() {
                            warn_!(
                                tool = %tool_call.name,
                                status = %status,
                                latency_ms = latency_ms,
                                "tool endpoint returned error status"
                            );
                            return ToolExecutionResult {
                                tool_use_id: tool_call.id.clone(),
                                content: format!("HTTP {}: {}", status, text),
                                is_error: true,
                                latency_ms,
                            };
                        }

                        // Try to parse as WebhookResponse, fall back to raw text
                        match serde_json::from_str::<WebhookResponse>(&text) {
                            Ok(webhook_resp) => ToolExecutionResult {
                                tool_use_id: tool_call.id.clone(),
                                content: webhook_resp
                                    .content
                                    .unwrap_or_else(|| "null".to_string()),
                                is_error: webhook_resp.is_error,
                                latency_ms,
                            },
                            Err(_) => ToolExecutionResult {
                                tool_use_id: tool_call.id.clone(),
                                content: text,
                                is_error: false,
                                latency_ms,
                            },
                        }
                    }
                    Ok(Err(e)) => ToolExecutionResult {
                        tool_use_id: tool_call.id.clone(),
                        content: format!("failed to read response: {}", e),
                        is_error: true,
                        latency_ms,
                    },
                    Err(_) => ToolExecutionResult {
                        tool_use_id: tool_call.id.clone(),
                        content: "timeout reading tool response".to_string(),
                        is_error: true,
                        latency_ms,
                    },
                }
            }
            Ok(Err(e)) => {
                warn_!(
                    tool = %tool_call.name,
                    error = %e,
                    latency_ms = latency_ms,
                    "tool execution failed"
                );
                ToolExecutionResult {
                    tool_use_id: tool_call.id.clone(),
                    content: format!("tool execution failed: {}", e),
                    is_error: true,
                    latency_ms,
                }
            }
            Err(_) => {
                warn_!(
                    tool = %tool_call.name,
                    latency_ms = latency_ms,
                    "tool execution timed out"
                );
                ToolExecutionResult {
                    tool_use_id: tool_call.id.clone(),
                    content: "tool execution timed out".to_string(),
                    is_error: true,
                    latency_ms,
                }
            }
        }
    }

    /// Execute all pending tool calls from a response.
    ///
    /// Returns a Vec of ContentBlock::ToolResult for each executed tool.
    /// Tools not found in the endpoint map receive an error result.
    pub async fn execute_all(
        &self,
        tool_calls: &[ToolCallInfo],
        endpoints: &HashMap<String, &ToolEndpoint>,
        config: &ToolConfig,
    ) -> Vec<ContentBlock> {
        let default_timeout = Duration::from_millis(config.effective_tool_timeout_ms());

        let mut results = Vec::with_capacity(tool_calls.len());

        for call in tool_calls {
            // Check permissions
            if !config.is_tool_permitted(&call.name) {
                results.push(ContentBlock::ToolResult {
                    tool_use_id: call.id.clone(),
                    content: vec![ToolResultContent::Text {
                        text: format!("tool '{}' is not permitted", call.name),
                    }],
                    is_error: Some(true),
                });
                continue;
            }

            match endpoints.get(&call.name) {
                Some(endpoint) => {
                    let tool_timeout = endpoint
                        .timeout_ms
                        .map(Duration::from_millis)
                        .unwrap_or(default_timeout);

                    let result = self.execute_tool(call, endpoint, tool_timeout).await;
                    results.push(ContentBlock::ToolResult {
                        tool_use_id: result.tool_use_id,
                        content: vec![ToolResultContent::Text {
                            text: result.content,
                        }],
                        is_error: if result.is_error { Some(true) } else { None },
                    });
                }
                None => {
                    debug_!(
                        tool = %call.name,
                        "tool not found in configured endpoints, returning error"
                    );
                    results.push(ContentBlock::ToolResult {
                        tool_use_id: call.id.clone(),
                        content: vec![ToolResultContent::Text {
                            text: format!(
                                "tool '{}' has no configured endpoint",
                                call.name
                            ),
                        }],
                        is_error: Some(true),
                    });
                }
            }
        }

        results
    }
}

impl Default for ToolExecutor {
    fn default() -> Self {
        Self::new()
    }
}

/// Extract ToolCallInfo from ContentBlock::ToolUse variants.
pub fn extract_tool_calls(content: &[ContentBlock]) -> Vec<ToolCallInfo> {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolUse { id, name, input } => Some(ToolCallInfo {
                id: id.clone(),
                name: name.clone(),
                input: input.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Maximum tool response body size (1 MB).
pub(crate) const MAX_TOOL_RESPONSE_BYTES: u64 = 1_048_576;

/// Validate a tool endpoint URL to prevent SSRF attacks.
///
/// Rejects URLs pointing to localhost, private IPs, link-local,
/// unspecified addresses, and cloud metadata endpoints.
///
/// **Limitation:** Only checks IP addresses that appear directly in the URL.
/// DNS names that resolve to private IPs bypass this check (e.g.,
/// `http://evil.com` → `127.0.0.1`). A full defense requires validating
/// the resolved IP at connect time using a custom DNS resolver/connector.
/// This is tracked as a known limitation; defense-in-depth (network-level
/// firewall rules) should be used in production deployments.
pub(crate) fn validate_endpoint_url(url: &str) -> Result<(), &'static str> {
    use std::net::IpAddr;

    let uri: hyper::Uri = url.parse().map_err(|_| "invalid URL")?;

    let host = uri.host().ok_or("missing host")?;

    // Check for localhost variants
    if host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host == "::1" {
        return Err("localhost not allowed");
    }

    // Check for IP-based hosts
    let host_clean = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = host_clean.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                if v4.is_private()
                    || v4.is_loopback()
                    || v4.is_unspecified()
                    || v4.is_link_local()
                    || (v4.octets()[0] == 169 && v4.octets()[1] == 254) // link-local / metadata
                {
                    return Err("private/reserved IP not allowed");
                }
            }
            IpAddr::V6(v6) => {
                if v6.is_loopback() || v6.is_unspecified() {
                    return Err("loopback/unspecified not allowed");
                }
                // Check IPv4-mapped IPv6 (::ffff:x.x.x.x)
                if let Some(v4) = v6.to_ipv4_mapped() {
                    if v4.is_private()
                        || v4.is_loopback()
                        || v4.is_unspecified()
                        || v4.is_link_local()
                        || (v4.octets()[0] == 169 && v4.octets()[1] == 254)
                    {
                        return Err("private/reserved IP not allowed (IPv4-mapped)");
                    }
                }
                // Check unique local (fc00::/7)
                let segments = v6.segments();
                if (segments[0] & 0xfe00) == 0xfc00 {
                    return Err("unique local IPv6 not allowed");
                }
                // Check link-local (fe80::/10)
                if (segments[0] & 0xffc0) == 0xfe80 {
                    return Err("link-local IPv6 not allowed");
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_tool_calls() {
        let content = vec![
            ContentBlock::Text {
                text: "Let me check the weather".into(),
                cache_control: None,
                annotations: None,
            },
            ContentBlock::ToolUse {
                id: "tu_1".into(),
                name: "get_weather".into(),
                input: serde_json::json!({"city": "Beijing"}),
            },
            ContentBlock::ToolUse {
                id: "tu_2".into(),
                name: "search".into(),
                input: serde_json::json!({"query": "Rust"}),
            },
        ];

        let calls = extract_tool_calls(&content);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].name, "get_weather");
        assert_eq!(calls[1].name, "search");
    }

    #[test]
    fn test_extract_tool_calls_empty() {
        let content = vec![ContentBlock::Text {
            text: "Hello".into(),
            cache_control: None,
            annotations: None,
        }];

        let calls = extract_tool_calls(&content);
        assert!(calls.is_empty());
    }

    #[test]
    fn test_webhook_request_serialize() {
        let req = WebhookRequest {
            tool_use_id: "tu_1".into(),
            name: "get_weather".into(),
            input: serde_json::json!({"city": "Beijing"}),
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("tool_use_id"));
        assert!(json.contains("get_weather"));
    }
}
