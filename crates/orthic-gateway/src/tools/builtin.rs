//! Built-in tool executors.
//!
//! Executes gateway-managed tools (web search, etc.) using the same
//! HTTP client infrastructure as the webhook tool executor.

use super::executor::{self, ToolExecutionResult};
use super::injection;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use orthic_route_protocol::BuiltinToolConfig;
use orthic_telemetry::{debug_, warn_};
use serde::Deserialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Execute a built-in tool call.
///
/// Routes to the appropriate executor based on tool name.
/// Returns a ToolExecutionResult compatible with the tool loop.
pub async fn execute_builtin_tool(
    tool_use_id: &str,
    tool_name: &str,
    input: &serde_json::Value,
    builtin_config: &BuiltinToolConfig,
    client: &Arc<HttpClient>,
) -> ToolExecutionResult {
    let t0 = Instant::now();

    if tool_name == injection::BUILTIN_WEB_SEARCH {
        if let Some(ref ws_config) = builtin_config.web_search {
            return execute_web_search(tool_use_id, input, ws_config, client, t0).await;
        }
        return ToolExecutionResult {
            tool_use_id: tool_use_id.to_string(),
            content: "web search not configured".into(),
            is_error: true,
            latency_ms: t0.elapsed().as_millis() as u64,
        };
    }

    ToolExecutionResult {
        tool_use_id: tool_use_id.to_string(),
        content: format!("unknown built-in tool: {tool_name}"),
        is_error: true,
        latency_ms: t0.elapsed().as_millis() as u64,
    }
}

/// Execute a web search via the configured search API endpoint.
async fn execute_web_search(
    tool_use_id: &str,
    input: &serde_json::Value,
    config: &orthic_route_protocol::WebSearchConfig,
    client: &Arc<HttpClient>,
    t0: Instant,
) -> ToolExecutionResult {
    let query = match input.get("query").and_then(|q| q.as_str()) {
        Some(q) => q,
        None => {
            return ToolExecutionResult {
                tool_use_id: tool_use_id.to_string(),
                content: "missing required 'query' parameter".into(),
                is_error: true,
                latency_ms: t0.elapsed().as_millis() as u64,
            }
        }
    };

    // Validate endpoint URL against SSRF
    if let Err(reason) = executor::validate_endpoint_url(&config.endpoint) {
        return ToolExecutionResult {
            tool_use_id: tool_use_id.to_string(),
            content: format!("search endpoint rejected: {reason}"),
            is_error: true,
            latency_ms: t0.elapsed().as_millis() as u64,
        };
    }

    debug_!(
        query = %query,
        endpoint = %config.endpoint,
        "executing built-in web search"
    );

    let body = serde_json::json!({
        "q": query,
        "num": config.effective_max_results(),
    });

    let body_bytes = match serde_json::to_vec(&body) {
        Ok(b) => b,
        Err(e) => {
            return ToolExecutionResult {
                tool_use_id: tool_use_id.to_string(),
                content: format!("failed to serialize request: {e}"),
                is_error: true,
                latency_ms: t0.elapsed().as_millis() as u64,
            }
        }
    };

    let request = match hyper::Request::builder()
        .method("POST")
        .uri(&config.endpoint)
        .header("content-type", "application/json")
        .header(config.effective_api_key_header(), &config.api_key)
        .body(Full::new(Bytes::from(body_bytes)))
    {
        Ok(r) => r,
        Err(e) => {
            return ToolExecutionResult {
                tool_use_id: tool_use_id.to_string(),
                content: format!("failed to build request: {e}"),
                is_error: true,
                latency_ms: t0.elapsed().as_millis() as u64,
            }
        }
    };

    let search_timeout = Duration::from_secs(15);
    let result = timeout(search_timeout, client.request(request)).await;
    let latency_ms = t0.elapsed().as_millis() as u64;

    match result {
        Ok(Ok(resp)) => {
            let status = resp.status();
            let limited = http_body_util::Limited::new(
                resp.into_body(),
                executor::MAX_TOOL_RESPONSE_BYTES as usize,
            );
            match timeout(search_timeout, limited.collect()).await {
                Ok(Ok(collected)) => {
                    let resp_bytes = collected.to_bytes();

                    if !status.is_success() {
                        warn_!(
                            status = %status,
                            latency_ms = latency_ms,
                            "web search endpoint returned error"
                        );
                        return ToolExecutionResult {
                            tool_use_id: tool_use_id.to_string(),
                            content: format!("search API returned HTTP {status}"),
                            is_error: true,
                            latency_ms,
                        };
                    }

                    let content = format_search_results(&resp_bytes, query);
                    ToolExecutionResult {
                        tool_use_id: tool_use_id.to_string(),
                        content,
                        is_error: false,
                        latency_ms,
                    }
                }
                Ok(Err(e)) => ToolExecutionResult {
                    tool_use_id: tool_use_id.to_string(),
                    content: format!("failed to read search response: {e}"),
                    is_error: true,
                    latency_ms,
                },
                Err(_) => ToolExecutionResult {
                    tool_use_id: tool_use_id.to_string(),
                    content: "timeout reading search response".into(),
                    is_error: true,
                    latency_ms,
                },
            }
        }
        Ok(Err(e)) => {
            warn_!(error = %e, latency_ms = latency_ms, "web search request failed");
            ToolExecutionResult {
                tool_use_id: tool_use_id.to_string(),
                content: format!("search request failed: {e}"),
                is_error: true,
                latency_ms,
            }
        }
        Err(_) => {
            warn_!(latency_ms = latency_ms, "web search request timed out");
            ToolExecutionResult {
                tool_use_id: tool_use_id.to_string(),
                content: "search request timed out".into(),
                is_error: true,
                latency_ms,
            }
        }
    }
}

/// Format search API response into a text summary for the LLM.
///
/// Supports Serper-style responses with `organic` results array.
/// Falls back to returning raw JSON if parsing fails.
fn format_search_results(resp_bytes: &[u8], query: &str) -> String {
    let text = String::from_utf8_lossy(resp_bytes);

    match serde_json::from_str::<SearchApiResponse>(&text) {
        Ok(resp) => {
            let mut output = format!("Search results for \"{query}\":\n\n");
            let results = resp.organic.unwrap_or_default();

            if results.is_empty() {
                output.push_str("No results found.");
                return output;
            }

            for (i, result) in results.iter().enumerate() {
                output.push_str(&format!("{}. {}\n", i + 1, result.title));
                output.push_str(&format!("   URL: {}\n", result.link));
                if let Some(ref snippet) = result.snippet {
                    output.push_str(&format!("   {snippet}\n"));
                }
                output.push('\n');
            }

            output
        }
        Err(_) => {
            // Return raw response if not Serper format
            text.to_string()
        }
    }
}

/// Serper-compatible search API response.
#[derive(Deserialize)]
struct SearchApiResponse {
    organic: Option<Vec<SearchResult>>,
}

/// Individual search result.
#[derive(Deserialize)]
struct SearchResult {
    title: String,
    link: String,
    snippet: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_search_results() {
        let json = serde_json::json!({
            "organic": [
                {
                    "title": "Rust Programming Language",
                    "link": "https://www.rust-lang.org/",
                    "snippet": "A language empowering everyone to build reliable software."
                },
                {
                    "title": "Rust (programming language) - Wikipedia",
                    "link": "https://en.wikipedia.org/wiki/Rust_(programming_language)",
                    "snippet": "Rust is a multi-paradigm programming language."
                }
            ]
        });

        let result = format_search_results(json.to_string().as_bytes(), "Rust programming");
        assert!(result.contains("Rust Programming Language"));
        assert!(result.contains("https://www.rust-lang.org/"));
        assert!(result.contains("reliable software"));
        assert!(result.contains("Wikipedia"));
    }

    #[test]
    fn test_format_empty_results() {
        let json = serde_json::json!({"organic": []});
        let result = format_search_results(json.to_string().as_bytes(), "test");
        assert!(result.contains("No results found"));
    }

    #[test]
    fn test_format_invalid_json() {
        let result = format_search_results(b"not json", "test");
        assert_eq!(result, "not json");
    }
}
