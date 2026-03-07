//! Tool execution configuration types.
//!
//! This module defines types for server-side tool execution,
//! allowing the gateway to run tools on behalf of clients via
//! HTTP webhook endpoints.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Tool execution configuration for a route.
///
/// When enabled, the gateway intercepts ToolUse blocks from LLM responses,
/// executes them via configured HTTP endpoints, and re-submits results
/// until the LLM produces a final response.
///
/// # Example YAML
///
/// ```yaml
/// tools:
///   enabled: true
///   max_iterations: 5
///   tool_timeout_ms: 10000
///   tools:
///     - name: get_weather
///       endpoint: "https://api.example.com/weather"
///     - name: search_docs
///       endpoint: "https://internal.example.com/search"
///       headers:
///         Authorization: "Bearer ${TOOL_API_KEY}"
///   permissions:
///     blocked_tools:
///       - dangerous_tool
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolConfig {
    /// Whether server-side tool execution is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Maximum tool loop iterations before returning partial response.
    /// Default: 10
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_iterations: Option<u32>,

    /// Timeout for each individual tool execution (ms).
    /// Default: 30000
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_timeout_ms: Option<u64>,

    /// Total timeout for the entire tool loop (ms).
    /// Default: 120000
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_timeout_ms: Option<u64>,

    /// Tool endpoint definitions available for this route.
    /// These are matched by name against ToolUse blocks in LLM responses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolEndpoint>>,

    /// Permission controls for tool execution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<ToolPermissions>,

    /// Built-in tool configurations for server-side execution.
    /// These tools are executed by the gateway itself, not via webhooks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<BuiltinToolConfig>,
}

/// Classification of tool execution mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolType {
    /// Passed through to the provider as-is (e.g., OpenAI's web_search).
    #[default]
    Native,
    /// Gateway executes via HTTP webhook endpoint.
    Webhook,
    /// Gateway-internal implementation (e.g., builtin web search).
    Builtin,
}

/// A tool endpoint that the gateway can execute via HTTP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolEndpoint {
    /// Tool name — must match the function name in the LLM's ToolUse block.
    pub name: String,

    /// HTTP endpoint URL to call when this tool is invoked.
    pub endpoint: String,

    /// Tool execution mode. Defaults to Native; inferred as Webhook when
    /// `endpoint` is present and `tool_type` is not explicitly set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_type: Option<ToolType>,

    /// HTTP method (default: POST).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,

    /// Additional headers to send with the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,

    /// Timeout override for this specific tool (ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

impl ToolEndpoint {
    /// Effective tool type: if not explicitly set and endpoint is present, infer Webhook.
    pub fn effective_tool_type(&self) -> ToolType {
        self.tool_type.unwrap_or(if !self.endpoint.is_empty() {
            ToolType::Webhook
        } else {
            ToolType::Native
        })
    }
}

/// Tool permission controls.
///
/// Whitelist takes precedence: if `allowed_tools` is set,
/// only those tools may be executed. `blocked_tools` is then ignored.
/// If only `blocked_tools` is set, all tools except those listed are allowed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolPermissions {
    /// Only allow these tools (whitelist). If set, all others are blocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_tools: Option<Vec<String>>,

    /// Block these tools (blacklist). Checked only when allowed_tools is None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_tools: Option<Vec<String>>,
}

/// Built-in tools the gateway can execute server-side.
///
/// When configured, the gateway converts non-native tool definitions
/// (e.g., WebSearch) into synthetic function calls for providers that
/// don't natively support them, and executes the tool server-side.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BuiltinToolConfig {
    /// Web search configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search: Option<WebSearchConfig>,
}

/// Web search tool configuration.
///
/// Configures a search API endpoint that the gateway calls when
/// executing web search tool calls server-side.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchConfig {
    /// Search API endpoint URL (e.g., "https://api.serper.dev/search").
    pub endpoint: String,

    /// API key for the search service.
    pub api_key: String,

    /// Header name for the API key (default: "x-api-key").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_header: Option<String>,

    /// Maximum number of search results to return (default: 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_results: Option<u32>,
}

impl WebSearchConfig {
    /// Effective max results (default: 5).
    pub fn effective_max_results(&self) -> u32 {
        self.max_results.unwrap_or(5)
    }

    /// Effective API key header name (default: "x-api-key").
    pub fn effective_api_key_header(&self) -> &str {
        self.api_key_header.as_deref().unwrap_or("x-api-key")
    }
}

impl ToolConfig {
    /// Effective max iterations (default: 10, capped at 100).
    pub fn effective_max_iterations(&self) -> u32 {
        self.max_iterations.unwrap_or(10).min(100)
    }

    /// Effective per-tool timeout in ms (default: 30000).
    pub fn effective_tool_timeout_ms(&self) -> u64 {
        self.tool_timeout_ms.unwrap_or(30_000)
    }

    /// Effective total loop timeout in ms (default: 120000).
    pub fn effective_loop_timeout_ms(&self) -> u64 {
        self.loop_timeout_ms.unwrap_or(120_000)
    }

    /// Build a lookup map from tool name → endpoint.
    pub fn endpoint_map(&self) -> HashMap<String, &ToolEndpoint> {
        self.tools
            .as_ref()
            .map(|tools| {
                tools.iter().map(|t| (t.name.clone(), t)).collect()
            })
            .unwrap_or_default()
    }

    /// Check if a tool name is permitted by the permission rules.
    pub fn is_tool_permitted(&self, name: &str) -> bool {
        let Some(ref perms) = self.permissions else {
            return true;
        };

        // Whitelist takes precedence
        if let Some(ref allowed) = perms.allowed_tools {
            return allowed.iter().any(|a| a == name);
        }

        // Blacklist
        if let Some(ref blocked) = perms.blocked_tools {
            return !blocked.iter().any(|b| b == name);
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_config_parse() {
        let yaml = r#"
enabled: true
max_iterations: 5
tool_timeout_ms: 10000
loop_timeout_ms: 60000
tools:
  - name: get_weather
    endpoint: "https://api.example.com/weather"
  - name: search_docs
    endpoint: "https://internal.example.com/search"
    method: POST
    headers:
      Authorization: "Bearer token123"
    timeout_ms: 5000
permissions:
  blocked_tools:
    - dangerous_tool
"#;
        let config: ToolConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.effective_max_iterations(), 5);
        assert_eq!(config.effective_tool_timeout_ms(), 10000);
        assert_eq!(config.effective_loop_timeout_ms(), 60000);

        let tools = config.tools.as_ref().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].name, "get_weather");
        assert_eq!(tools[0].endpoint, "https://api.example.com/weather");
        assert!(tools[0].method.is_none());
        assert_eq!(tools[1].name, "search_docs");
        assert_eq!(tools[1].method, Some("POST".to_string()));
        assert_eq!(
            tools[1].headers.as_ref().unwrap().get("Authorization"),
            Some(&"Bearer token123".to_string())
        );
        assert_eq!(tools[1].timeout_ms, Some(5000));
    }

    #[test]
    fn test_minimal_config() {
        let yaml = r#"
enabled: true
"#;
        let config: ToolConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.effective_max_iterations(), 10);
        assert_eq!(config.effective_tool_timeout_ms(), 30_000);
        assert_eq!(config.effective_loop_timeout_ms(), 120_000);
        assert!(config.tools.is_none());
    }

    #[test]
    fn test_default_config() {
        let config = ToolConfig::default();
        assert!(config.enabled.is_none());
        assert!(config.tools.is_none());
        assert!(config.permissions.is_none());
    }

    #[test]
    fn test_endpoint_map() {
        let config = ToolConfig {
            tools: Some(vec![
                ToolEndpoint {
                    name: "get_weather".to_string(),
                    endpoint: "https://weather.api/v1".to_string(),
                    tool_type: None,
                    method: None,
                    headers: None,
                    timeout_ms: None,
                },
                ToolEndpoint {
                    name: "search".to_string(),
                    endpoint: "https://search.api/v1".to_string(),
                    tool_type: None,
                    method: None,
                    headers: None,
                    timeout_ms: None,
                },
            ]),
            ..Default::default()
        };

        let map = config.endpoint_map();
        assert_eq!(map.len(), 2);
        assert_eq!(
            map.get("get_weather").unwrap().endpoint,
            "https://weather.api/v1"
        );
        assert_eq!(
            map.get("search").unwrap().endpoint,
            "https://search.api/v1"
        );
    }

    #[test]
    fn test_permissions_whitelist() {
        let config = ToolConfig {
            permissions: Some(ToolPermissions {
                allowed_tools: Some(vec!["get_weather".to_string(), "search".to_string()]),
                blocked_tools: None,
            }),
            ..Default::default()
        };

        assert!(config.is_tool_permitted("get_weather"));
        assert!(config.is_tool_permitted("search"));
        assert!(!config.is_tool_permitted("dangerous"));
    }

    #[test]
    fn test_permissions_blacklist() {
        let config = ToolConfig {
            permissions: Some(ToolPermissions {
                allowed_tools: None,
                blocked_tools: Some(vec!["dangerous".to_string()]),
            }),
            ..Default::default()
        };

        assert!(config.is_tool_permitted("get_weather"));
        assert!(config.is_tool_permitted("search"));
        assert!(!config.is_tool_permitted("dangerous"));
    }

    #[test]
    fn test_permissions_whitelist_overrides_blacklist() {
        let config = ToolConfig {
            permissions: Some(ToolPermissions {
                allowed_tools: Some(vec!["get_weather".to_string()]),
                blocked_tools: Some(vec!["get_weather".to_string()]),
            }),
            ..Default::default()
        };

        // Whitelist takes precedence — get_weather is allowed
        assert!(config.is_tool_permitted("get_weather"));
        assert!(!config.is_tool_permitted("search"));
    }

    #[test]
    fn test_no_permissions() {
        let config = ToolConfig::default();
        assert!(config.is_tool_permitted("anything"));
    }

    #[test]
    fn test_full_route_config_with_tools() {
        let yaml = r#"
routing:
  targets:
    - provider_id: "prv_openai"
      model: "gpt-4o"

tools:
  enabled: true
  max_iterations: 5
  tool_timeout_ms: 10000
  tools:
    - name: get_weather
      endpoint: "https://api.example.com/weather"
    - name: search_docs
      endpoint: "https://internal.example.com/search"
      headers:
        Authorization: "Bearer secret"
  permissions:
    blocked_tools:
      - dangerous_tool
"#;
        let config: crate::ParsedRouteConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(config.routing.is_some());
        let tools = config.tools.unwrap();
        assert_eq!(tools.enabled, Some(true));
        assert_eq!(tools.effective_max_iterations(), 5);
        assert_eq!(tools.tools.as_ref().unwrap().len(), 2);
        assert!(!tools.is_tool_permitted("dangerous_tool"));
        assert!(tools.is_tool_permitted("get_weather"));
    }

    #[test]
    fn test_builtin_web_search_config() {
        let yaml = r#"
enabled: true
builtin:
  web_search:
    endpoint: "https://api.serper.dev/search"
    api_key: "test_key"
    max_results: 3
"#;
        let config: ToolConfig = serde_yaml::from_str(yaml).unwrap();
        let builtin = config.builtin.unwrap();
        let ws = builtin.web_search.unwrap();
        assert_eq!(ws.endpoint, "https://api.serper.dev/search");
        assert_eq!(ws.api_key, "test_key");
        assert_eq!(ws.effective_max_results(), 3);
        assert_eq!(ws.effective_api_key_header(), "x-api-key");
    }

    #[test]
    fn test_builtin_web_search_defaults() {
        let yaml = r#"
enabled: true
builtin:
  web_search:
    endpoint: "https://api.serper.dev/search"
    api_key: "key"
"#;
        let config: ToolConfig = serde_yaml::from_str(yaml).unwrap();
        let ws = config.builtin.unwrap().web_search.unwrap();
        assert_eq!(ws.effective_max_results(), 5);
        assert_eq!(ws.effective_api_key_header(), "x-api-key");
    }

    #[test]
    fn test_builtin_custom_api_key_header() {
        let yaml = r#"
enabled: true
builtin:
  web_search:
    endpoint: "https://api.example.com/search"
    api_key: "key"
    api_key_header: "Authorization"
"#;
        let config: ToolConfig = serde_yaml::from_str(yaml).unwrap();
        let ws = config.builtin.unwrap().web_search.unwrap();
        assert_eq!(ws.effective_api_key_header(), "Authorization");
    }

    #[test]
    fn test_config_without_builtin() {
        let config = ToolConfig::default();
        assert!(config.builtin.is_none());
    }

    #[test]
    fn test_tool_type_default_is_native() {
        assert_eq!(ToolType::default(), ToolType::Native);
    }

    #[test]
    fn test_effective_tool_type_infers_webhook() {
        let endpoint = ToolEndpoint {
            name: "get_weather".into(),
            endpoint: "https://api.example.com/weather".into(),
            tool_type: None,
            method: None,
            headers: None,
            timeout_ms: None,
        };
        assert_eq!(endpoint.effective_tool_type(), ToolType::Webhook);
    }

    #[test]
    fn test_effective_tool_type_explicit() {
        let endpoint = ToolEndpoint {
            name: "web_search".into(),
            endpoint: String::new(),
            tool_type: Some(ToolType::Builtin),
            method: None,
            headers: None,
            timeout_ms: None,
        };
        assert_eq!(endpoint.effective_tool_type(), ToolType::Builtin);
    }

    #[test]
    fn test_tool_type_serde() {
        let yaml = r#"
enabled: true
tools:
  - name: get_weather
    endpoint: "https://api.example.com/weather"
    tool_type: webhook
  - name: web_search
    endpoint: ""
    tool_type: builtin
  - name: code_interpreter
    endpoint: ""
    tool_type: native
"#;
        let config: ToolConfig = serde_yaml::from_str(yaml).unwrap();
        let tools = config.tools.unwrap();
        assert_eq!(tools[0].tool_type, Some(ToolType::Webhook));
        assert_eq!(tools[1].tool_type, Some(ToolType::Builtin));
        assert_eq!(tools[2].tool_type, Some(ToolType::Native));
    }
}
