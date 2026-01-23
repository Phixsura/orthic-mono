//! Core proxy functionality with extensible hook system.
//!
//! Hooks allow customization of request processing at various stages:
//!
//! - `on_request`: Authentication, validation
//! - `before_forward`: Request modification
//! - `on_stream_chunk`: Streaming response processing
//! - `after_response`: Billing, logging
//! - `on_error`: Error handling

pub mod config;
pub mod hooks;
pub mod middleware;
pub mod proxy;
pub mod routing;
pub mod server;

pub use config::{ConfigError, GatewayConfig};
pub use hooks::{HookContext, HookError, Hooks, NoopHooks, ProxyError, Usage};
pub use server::{ProxyService, Server};
