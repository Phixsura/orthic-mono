//! Built-in tool injection.
//!
//! Converts non-native tool definitions (WebSearch, FileSearch, etc.) into
//! synthetic Function tool definitions that any LLM provider can understand.
//! When the LLM calls the synthetic function, the gateway executes the
//! built-in tool server-side.

use orthic_providers::{ToolDefinition, UniversalRequest};
use orthic_route_protocol::BuiltinToolConfig;

/// Synthetic function name for gateway-executed web search.
pub const BUILTIN_WEB_SEARCH: &str = "__orthic_web_search";

/// Inject synthetic function tools for non-native built-in tool definitions.
///
/// Scans the request's tool definitions for built-in types (WebSearch, etc.)
/// and replaces them with equivalent Function definitions that any provider
/// can handle. Returns true if any tools were injected.
pub fn inject_builtin_tools(
    request: &mut UniversalRequest,
    builtin_config: &BuiltinToolConfig,
) -> bool {
    let Some(tools) = &mut request.tools else {
        return false;
    };

    let mut injected = false;
    let mut new_tools = Vec::with_capacity(tools.len());

    for tool in tools.drain(..) {
        match tool {
            ToolDefinition::WebSearch { .. } if builtin_config.web_search.is_some() => {
                new_tools.push(synthetic_web_search_tool());
                injected = true;
            }
            other => new_tools.push(other),
        }
    }

    *tools = new_tools;
    injected
}

/// Check if a tool name is a gateway built-in tool.
pub fn is_builtin_tool(name: &str) -> bool {
    name == BUILTIN_WEB_SEARCH
}

fn synthetic_web_search_tool() -> ToolDefinition {
    ToolDefinition::Function {
        name: BUILTIN_WEB_SEARCH.into(),
        description: "Search the web for current information.".into(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "The search query"
                }
            },
            "required": ["query"]
        }),
        strict: None,
        cache_control: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orthic_providers::ToolDefinition;
    use orthic_route_protocol::WebSearchConfig;

    fn web_search_config() -> BuiltinToolConfig {
        BuiltinToolConfig {
            web_search: Some(WebSearchConfig {
                endpoint: "https://api.serper.dev/search".into(),
                api_key: "test_key".into(),
                api_key_header: None,
                max_results: None,
            }),
        }
    }

    #[test]
    fn test_inject_converts_web_search() {
        let config = web_search_config();
        let mut req = UniversalRequest {
            tools: Some(vec![
                ToolDefinition::WebSearch {
                    search_context_size: Some("medium".into()),
                },
                ToolDefinition::Function {
                    name: "get_weather".into(),
                    description: "Get weather".into(),
                    parameters: serde_json::json!({}),
                    strict: None,
                    cache_control: None,
                },
            ]),
            ..Default::default()
        };

        let injected = inject_builtin_tools(&mut req, &config);
        assert!(injected);

        let tools = req.tools.unwrap();
        assert_eq!(tools.len(), 2);
        assert!(
            matches!(&tools[0], ToolDefinition::Function { name, .. } if name == BUILTIN_WEB_SEARCH)
        );
        assert!(
            matches!(&tools[1], ToolDefinition::Function { name, .. } if name == "get_weather")
        );
    }

    #[test]
    fn test_inject_no_builtin_config() {
        let config = BuiltinToolConfig::default();
        let mut req = UniversalRequest {
            tools: Some(vec![ToolDefinition::WebSearch {
                search_context_size: None,
            }]),
            ..Default::default()
        };

        let injected = inject_builtin_tools(&mut req, &config);
        assert!(!injected);
        // WebSearch should remain unchanged when no builtin config
        assert!(matches!(
            &req.tools.unwrap()[0],
            ToolDefinition::WebSearch { .. }
        ));
    }

    #[test]
    fn test_inject_no_tools() {
        let config = web_search_config();
        let mut req = UniversalRequest::default();

        let injected = inject_builtin_tools(&mut req, &config);
        assert!(!injected);
    }

    #[test]
    fn test_is_builtin_tool() {
        assert!(is_builtin_tool(BUILTIN_WEB_SEARCH));
        assert!(!is_builtin_tool("get_weather"));
        assert!(!is_builtin_tool(""));
    }
}
