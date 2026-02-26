//! orthic-console - Unified management console backend.
//!
//! This crate provides the REST API for managing:
//! - API Keys
//! - Endpoints
//! - Providers
//! - Usage statistics
//! - Billing
//! - Webhooks
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                     Dashboard (Frontend)                         │
//! └─────────────────────────────────────────────────────────────────┘
//!         │                       │                       │
//!         ▼                       ▼                       ▼
//! ┌───────────────────┐   ┌───────────────────┐   ┌───────────────────┐
//! │   orthic-user     │   │  orthic-console   │   │ orthic-gateway   │
//! │   (Auth/RBAC)     │◄──│   (Management)    │   │    (Proxy)        │
//! └───────────────────┘   └───────────────────┘   └───────────────────┘
//!                                 │                       │
//!                                 └───────────┬───────────┘
//!                                             ▼
//!                                    ┌───────────────┐
//!                                    │  PostgreSQL   │
//!                                    └───────────────┘
//! ```
//!
//! # Usage
//!
//! ```ignore
//! use orthic_console::{config, init, build_router};
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     let context = init::initialize().await?;
//!     let app = build_router(context.state);
//!
//!     let listener = tokio::net::TcpListener::bind(&context.config.server.addr()).await?;
//!     axum::serve(listener, app).await?;
//!     Ok(())
//! }
//! ```

pub mod api;
pub mod config;
pub mod dto;
pub mod error;
pub mod init;
pub mod middleware;
pub mod pagination;
pub mod service;
pub mod state;
pub mod worker;

pub use config::Config;
pub use error::{ConsoleError, ConsoleResult, ValidationError};
pub use init::{build_router, initialize, InitContext};
pub use middleware::{
    Claims, FallbackWorkspaceId, JwtValidator, OrgContext, StrictWorkspaceId, UserContext,
};
pub use pagination::{Paginated, PaginationQuery};
pub use state::AppState;
pub use worker::SyntheticTrafficWorker;
