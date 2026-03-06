//! Tool execution loop.
//!
//! Implements the iterative forwarding pattern:
//! 1. Forward request to LLM provider
//! 2. If response contains ToolUse blocks:
//!    a. Execute tools via ToolExecutor
//!    b. Append assistant message (with ToolUse) + user message (with ToolResults) to messages
//!    c. Re-forward augmented request
//!    d. Repeat until no ToolUse or max iterations
//! 3. Return final response with accumulated usage

use super::builtin::execute_builtin_tool;
use super::executor::{extract_tool_calls, ToolExecutor};
use super::injection;
use orthic_providers::{
    ContentBlock, ProviderError, Role, StopReason, ToolResultContent, UniversalMessage,
    UniversalRequest, UniversalResponse, Usage,
};
use orthic_route_protocol::{BuiltinToolConfig, ToolConfig};
use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Metrics from the tool loop execution.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolLoopMetrics {
    /// Number of loop iterations (0 = no tool use detected).
    pub iterations: u32,
    /// Total tool calls executed across all iterations.
    pub total_tool_calls: u32,
    /// Number of tool calls that returned errors.
    pub tool_errors: u32,
    /// Cumulative time spent executing tools (ms).
    pub total_tool_latency_ms: u64,
    /// Cumulative usage across all iterations.
    pub total_usage: AccumulatedUsage,
}

/// Accumulated token usage across tool loop iterations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccumulatedUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

impl AccumulatedUsage {
    fn add(&mut self, usage: &Usage) {
        self.input_tokens += usage.input_tokens;
        self.output_tokens += usage.output_tokens;
    }
}

/// Run the tool execution loop.
///
/// Forwards the request to the LLM provider via `forward_fn`, then iteratively
/// executes any ToolUse blocks and re-submits until the LLM returns a final
/// response without tool calls or the iteration limit is reached.
///
/// When `builtin_config` is provided, non-native tool definitions (e.g.
/// WebSearch) are converted to synthetic Function tools before the initial
/// forward, and built-in tool calls are executed server-side.
///
/// # Arguments
///
/// * `forward_fn` - Async function that forwards a request to the LLM provider
/// * `initial_req` - The original request to forward
/// * `tool_config` - Tool execution configuration from the route
/// * `tool_executor` - HTTP webhook executor
/// * `builtin_config` - Optional built-in tool configuration
///
/// # Returns
///
/// Final response and loop metrics. If max iterations is reached, returns the
/// last response (which may still contain ToolUse blocks).
pub async fn run_tool_loop<F, Fut>(
    forward_fn: F,
    mut initial_req: UniversalRequest,
    tool_config: &ToolConfig,
    tool_executor: &ToolExecutor,
    builtin_config: Option<&BuiltinToolConfig>,
) -> Result<(UniversalResponse, ToolLoopMetrics), ProviderError>
where
    F: Fn(UniversalRequest) -> Fut,
    Fut: std::future::Future<Output = Result<UniversalResponse, ProviderError>>,
{
    let max_iterations = tool_config.effective_max_iterations();
    let loop_timeout = Duration::from_millis(tool_config.effective_loop_timeout_ms());
    let loop_start = Instant::now();

    // Inject synthetic function tools for built-in tool definitions.
    // This converts e.g. WebSearch → __orthic_web_search Function so any
    // provider can understand and call them.
    if let Some(bc) = builtin_config {
        if injection::inject_builtin_tools(&mut initial_req, bc) {
            debug_!("injected built-in tool definitions as synthetic functions");
        }
    }

    let endpoint_map = tool_config.endpoint_map();
    let mut metrics = ToolLoopMetrics::default();
    let mut current_req = initial_req;

    // Initial forward
    let mut response = forward_fn(current_req.clone()).await?;
    metrics.total_usage.add(&response.usage);

    for iteration in 0..max_iterations {
        // Check if response has tool use
        let tool_calls = extract_tool_calls(&response.content);
        if tool_calls.is_empty() {
            break;
        }

        // Check loop timeout
        if loop_start.elapsed() > loop_timeout {
            warn_!(
                iteration = iteration,
                elapsed_ms = loop_start.elapsed().as_millis() as u64,
                "tool loop timeout reached, returning partial response"
            );
            break;
        }

        metrics.iterations += 1;
        metrics.total_tool_calls += tool_calls.len() as u32;

        debug_!(
            iteration = iteration + 1,
            tool_count = tool_calls.len(),
            tools = ?tool_calls.iter().map(|t| &t.name).collect::<Vec<_>>(),
            "executing tool calls"
        );

        // Execute all tool calls — route built-in tools to the built-in
        // executor, everything else to the webhook executor.
        let tool_t0 = Instant::now();
        let tool_results = execute_tool_calls(
            &tool_calls,
            tool_executor,
            &endpoint_map,
            tool_config,
            builtin_config,
        )
        .await;
        let tool_latency = tool_t0.elapsed().as_millis() as u64;
        metrics.total_tool_latency_ms += tool_latency;

        // Count errors
        for result in &tool_results {
            if let ContentBlock::ToolResult { is_error: Some(true), .. } = result {
                metrics.tool_errors += 1;
            }
        }

        // Append assistant message (the response with ToolUse blocks)
        // and user message (with ToolResult blocks) to conversation
        let assistant_msg = UniversalMessage::with_blocks(
            Role::Assistant,
            response.content.clone(),
        );
        let tool_result_msg = UniversalMessage::with_blocks(
            Role::User,
            tool_results,
        );

        current_req.messages.push(assistant_msg);
        current_req.messages.push(tool_result_msg);

        // Disable streaming for tool loop re-requests
        current_req.stream = false;

        // Re-forward with augmented messages
        response = forward_fn(current_req.clone()).await?;
        metrics.total_usage.add(&response.usage);

        info_!(
            iteration = iteration + 1,
            tool_count = tool_calls.len(),
            tool_latency_ms = tool_latency,
            has_more_tools = response.stop_reason == Some(StopReason::ToolUse),
            "tool loop iteration complete"
        );
    }

    // Update response usage with accumulated totals
    response.usage.input_tokens = metrics.total_usage.input_tokens;
    response.usage.output_tokens = metrics.total_usage.output_tokens;

    Ok((response, metrics))
}

/// Execute tool calls, routing built-in tools to the built-in executor
/// and webhook tools to the ToolExecutor.
async fn execute_tool_calls(
    tool_calls: &[super::executor::ToolCallInfo],
    tool_executor: &ToolExecutor,
    endpoints: &std::collections::HashMap<String, &orthic_route_protocol::ToolEndpoint>,
    config: &ToolConfig,
    builtin_config: Option<&BuiltinToolConfig>,
) -> Vec<ContentBlock> {
    let default_timeout = Duration::from_millis(config.effective_tool_timeout_ms());
    let mut results = Vec::with_capacity(tool_calls.len());

    for call in tool_calls {
        // Check permissions first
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

        // Route built-in tools to the built-in executor
        if injection::is_builtin_tool(&call.name) {
            if let Some(bc) = builtin_config {
                let result = execute_builtin_tool(
                    &call.id,
                    &call.name,
                    &call.input,
                    bc,
                    tool_executor.client(),
                )
                .await;
                results.push(ContentBlock::ToolResult {
                    tool_use_id: result.tool_use_id,
                    content: vec![ToolResultContent::Text {
                        text: result.content,
                    }],
                    is_error: if result.is_error { Some(true) } else { None },
                });
                continue;
            }
        }

        // Webhook tools — existing path
        match endpoints.get(&call.name) {
            Some(endpoint) => {
                let tool_timeout = endpoint
                    .timeout_ms
                    .map(Duration::from_millis)
                    .unwrap_or(default_timeout);

                let result = tool_executor.execute_tool(call, endpoint, tool_timeout).await;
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
                        text: format!("tool '{}' has no configured endpoint", call.name),
                    }],
                    is_error: Some(true),
                });
            }
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use orthic_providers::Usage;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// Install rustls crypto provider for tests that create ToolExecutor.
    fn init_crypto() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    fn text_response(text: &str) -> UniversalResponse {
        UniversalResponse {
            id: "resp_1".into(),
            model: "gpt-4".into(),
            content: vec![ContentBlock::Text {
                text: text.into(),
                cache_control: None,
                annotations: None,
            }],
            stop_reason: Some(StopReason::Stop),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
        }
    }

    fn tool_use_response() -> UniversalResponse {
        UniversalResponse {
            id: "resp_1".into(),
            model: "gpt-4".into(),
            content: vec![ContentBlock::ToolUse {
                id: "tu_1".into(),
                name: "get_weather".into(),
                input: serde_json::json!({"city": "Beijing"}),
            }],
            stop_reason: Some(StopReason::ToolUse),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 8,
                ..Default::default()
            },
            status: None,
            provider_metadata: None,
        }
    }

    #[tokio::test]
    async fn test_no_tool_use() {
        init_crypto();
        let config = ToolConfig {
            enabled: Some(true),
            max_iterations: Some(5),
            ..Default::default()
        };
        let executor = ToolExecutor::new();

        let (resp, metrics) = run_tool_loop(
            |_req| async { Ok(text_response("Hello!")) },
            UniversalRequest {
                model: "gpt-4".into(),
                messages: vec![UniversalMessage::text(Role::User, "Hi")],
                ..Default::default()
            },
            &config,
            &executor,
            None,
        )
        .await
        .unwrap();

        assert_eq!(resp.content.len(), 1);
        assert_eq!(metrics.iterations, 0);
        assert_eq!(metrics.total_tool_calls, 0);
    }

    #[tokio::test]
    async fn test_max_iterations_reached() {
        init_crypto();
        let config = ToolConfig {
            enabled: Some(true),
            max_iterations: Some(2),
            ..Default::default()
        };
        let executor = ToolExecutor::new();

        let call_count = Arc::new(AtomicU32::new(0));
        let cc = call_count.clone();

        let (_resp, metrics) = run_tool_loop(
            move |_req| {
                let cc = cc.clone();
                async move {
                    cc.fetch_add(1, Ordering::SeqCst);
                    // Always return tool use
                    Ok(tool_use_response())
                }
            },
            UniversalRequest {
                model: "gpt-4".into(),
                messages: vec![UniversalMessage::text(Role::User, "Hi")],
                ..Default::default()
            },
            &config,
            &executor,
            None,
        )
        .await
        .unwrap();

        // Initial call + 2 iterations = 3 total forward calls
        assert_eq!(call_count.load(Ordering::SeqCst), 3);
        assert_eq!(metrics.iterations, 2);
        // Tools won't have endpoints so they'll get error results,
        // but the loop still counts them
        assert_eq!(metrics.total_tool_calls, 2);
    }

    #[tokio::test]
    async fn test_tool_loop_stops_on_text_response() {
        init_crypto();
        let config = ToolConfig {
            enabled: Some(true),
            max_iterations: Some(10),
            ..Default::default()
        };
        let executor = ToolExecutor::new();

        let call_count = Arc::new(AtomicU32::new(0));
        let cc = call_count.clone();

        let (resp, metrics) = run_tool_loop(
            move |_req| {
                let cc = cc.clone();
                async move {
                    let count = cc.fetch_add(1, Ordering::SeqCst);
                    if count == 0 {
                        // First call returns tool use
                        Ok(tool_use_response())
                    } else {
                        // Second call returns text
                        Ok(text_response("The weather in Beijing is sunny."))
                    }
                }
            },
            UniversalRequest {
                model: "gpt-4".into(),
                messages: vec![UniversalMessage::text(Role::User, "What's the weather?")],
                ..Default::default()
            },
            &config,
            &executor,
            None,
        )
        .await
        .unwrap();

        assert_eq!(call_count.load(Ordering::SeqCst), 2);
        assert_eq!(metrics.iterations, 1);
        assert_eq!(metrics.total_tool_calls, 1);
        // Final response should be the text response
        assert!(matches!(&resp.content[0], ContentBlock::Text { text, .. } if text.contains("sunny")));
    }

    #[tokio::test]
    async fn test_accumulated_usage() {
        init_crypto();
        let config = ToolConfig {
            enabled: Some(true),
            max_iterations: Some(10),
            ..Default::default()
        };
        let executor = ToolExecutor::new();

        let call_count = Arc::new(AtomicU32::new(0));
        let cc = call_count.clone();

        let (resp, metrics) = run_tool_loop(
            move |_req| {
                let cc = cc.clone();
                async move {
                    let count = cc.fetch_add(1, Ordering::SeqCst);
                    if count == 0 {
                        Ok(tool_use_response()) // 10 in, 8 out
                    } else {
                        Ok(text_response("Done")) // 10 in, 5 out
                    }
                }
            },
            UniversalRequest {
                model: "gpt-4".into(),
                messages: vec![UniversalMessage::text(Role::User, "Hi")],
                ..Default::default()
            },
            &config,
            &executor,
            None,
        )
        .await
        .unwrap();

        // 2 calls: (10+10) input, (8+5) output
        assert_eq!(metrics.total_usage.input_tokens, 20);
        assert_eq!(metrics.total_usage.output_tokens, 13);
        assert_eq!(resp.usage.input_tokens, 20);
        assert_eq!(resp.usage.output_tokens, 13);
    }
}
