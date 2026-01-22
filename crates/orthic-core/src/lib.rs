//! Orthic Gateway core - high performance LLM proxy.
//!
//! This crate provides the core proxy functionality with an extensible hook system.
//! Hooks allow customization of request processing at various stages:
//!
//! - `on_request`: Authentication, validation
//! - `before_forward`: Request modification
//! - `on_stream_chunk`: Streaming response processing
//! - `after_response`: Billing, logging
//! - `on_error`: Error handling
//!
//! ## Configuration
//!
//! Open-source deployments can use TOML configuration files:
//!
//! ```ignore
//! use orthic_core::config::GatewayConfig;
//!
//! let config = GatewayConfig::from_file("orthic.yaml")?;
//! let registry = config.build_registry()?;
//! let service = ProxyService::new(registry);
//! ```

pub mod config;
pub mod hooks;
pub mod middleware;
pub mod proxy;
pub mod routing;
pub mod server;

pub use config::{GatewayConfig, ConfigError};
pub use hooks::{HookContext, HookError, Hooks, NoopHooks, ProxyError, Usage};
pub use server::{ProxyService, Server};
