//! Server-side tool execution gateway.
//!
//! Provides the ability for the gateway to execute tool calls on behalf
//! of clients. When a route has tool execution enabled, the gateway
//! intercepts ToolUse blocks from LLM responses, executes them via
//! configured HTTP endpoints, and re-submits results until the LLM
//! produces a final response.
//!
//! ## Architecture
//!
//! ```text
//! Client → Gateway → LLM
//!                      ↓ (ToolUse)
//!                    ToolExecutor → HTTP endpoint
//!                      ↓ (ToolResult)
//!                    Gateway → LLM (re-request)
//!                      ↓ (final Text response)
//! Client ← Gateway
//! ```

mod builtin;
mod executor;
mod injection;
mod tool_loop;

pub use executor::{ToolCallInfo, ToolExecutionResult, ToolExecutor};
pub use injection::{inject_builtin_tools, is_builtin_tool, BUILTIN_WEB_SEARCH};
pub use tool_loop::{run_tool_loop, run_tool_loop_with_progress, GatewayEvent, ToolLoopMetrics};
