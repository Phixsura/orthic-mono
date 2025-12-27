//! Airlock enterprise gateway features.
//!
//! This crate extends `airlock-core` with enterprise features via the Hook system:
//! - API key authentication
//! - Quota management (RPM, TPM, TPD)
//! - Credit/billing tracking
//! - Dynamic provider forwarding
//! - Management API
//!
//! ## Architecture
//!
//! Use `GatewayService` for enterprise mode:
//!
//! ```ignore
//! use airlock_gateway::{GatewayService, GatewayServer};
//!
//! let service = GatewayService::new(store, quota, billing);
//! let server = GatewayServer::new(addr, service);
//! server.run().await?;
//! ```
//!
//! This composes:
//! - `airlock_core::ProxyService<EnterpriseHooks>` for chat completions
//! - `ManagementApi` for admin endpoints (`/api/v1/*`)

pub mod api;
pub mod audit;
pub mod auth;
pub mod config;
pub mod context_store;
pub mod error;
pub mod filter;
pub mod forwarder;
pub mod gateway;
pub mod hooks;
pub mod pipeline;
pub mod quota;
pub mod ratelimit;
pub mod retention;
pub mod signature;

pub use api::ManagementApi;
pub use config::{load_from_args, Config, Mode};
pub use error::OrthicError;
pub use forwarder::DynamicForwarder;
pub use gateway::{GatewayServer, GatewayService};
pub use hooks::{EnterpriseHooks, EnterpriseHooksBuilder};
pub use retention::ChatLogRetention;
