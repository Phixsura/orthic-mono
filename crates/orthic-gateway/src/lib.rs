//! Orthic Gateway enterprise gateway features.
//!
//! This crate extends `orthic-core` with enterprise features via the Hook system:
//! - API key authentication
//! - Quota management (RPM, TPM, TPD)
//! - Credit/billing tracking
//! - Dynamic provider forwarding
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
//! This composes:
//! - `orthic_core::ProxyService<EnterpriseHooks>` for chat completions
//!
//! Note: Management API has been moved to orthic-console crate.

pub mod audit;
pub mod auth;
pub mod config;
pub mod context_store;
pub mod error;
pub mod feedback;
pub mod filter;
pub mod forwarder;
pub mod gateway;
pub mod hooks;
pub mod internal;
#[cfg(feature = "openapi")]
pub mod openapi;
pub mod pipeline;
pub mod quota;
pub mod retention;
pub mod routing;
pub mod sidecar;
pub mod utils;

pub use config::{load_from_args, Config, SidecarConfigYaml};
pub use error::OrthicError;
pub use feedback::FeedbackHandler;
pub use forwarder::DynamicForwarder;
pub use gateway::{GatewayServer, GatewayService, ModelListResponse, ModelObject};
pub use hooks::EnterpriseHooks;
pub use retention::ChatLogRetention;
pub use routing::{ResolvedTarget, RouteAuthContext, RoutingConfig, RoutingTarget};
pub use sidecar::{OptionalSidecar, SidecarClient, SidecarConfig, SidecarError};
