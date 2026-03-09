//! Orthic Gateway - enterprise LLM gateway.
//!
//! This crate provides:
//! - Core proxy functionality with extensible hook system
//! - Enterprise features: API key auth, quota, billing, dynamic forwarding
//!
//! ## Architecture
//!
//! Use `GatewayService` for enterprise mode:
//!
//! ```ignore
//! use orthic_gateway::{GatewayService, GatewayServer};
//!
//! let service = GatewayService::new(store, quota, billing);
//! let server = GatewayServer::new(addr, service);
//! server.run().await?;
//! ```
//!
//! Note: Management API has been moved to orthic-console crate.

pub mod alert;
pub mod audit;
pub mod auth;
pub mod config;
pub mod context_store;
pub mod core;
pub mod error;
pub mod feedback;
pub mod filter;
pub mod forwarder;
pub mod gateway;
pub mod hooks;
pub(crate) mod http_client;
pub mod internal;
#[cfg(feature = "openapi")]
pub mod openapi;
pub mod pipeline;
pub mod policy;
pub mod quota;
pub mod retention;
pub mod routing;
pub mod sidecar;
pub mod tools;
pub mod utils;

/// Shared HTTPS connector type used across gateway modules.
pub(crate) type HttpsConnector =
    hyper_rustls::HttpsConnector<hyper_util::client::legacy::connect::HttpConnector>;

pub use config::{load_from_args, Config, SidecarConfigYaml};
pub use error::OrthicError;
pub use feedback::FeedbackHandler;
pub use forwarder::DynamicForwarder;
pub use gateway::{GatewayServer, GatewayService, ModelListResponse, ModelObject};
pub use hooks::EnterpriseHooks;
pub use retention::ChatLogRetention;
pub use routing::{
    MetricsSnapshot, ProviderMetrics, ResolvedTarget, RouteAuthContext, RoutingConfig,
    RoutingTarget,
};
pub use sidecar::{OptionalSidecar, SidecarClient, SidecarConfig, SidecarError};
