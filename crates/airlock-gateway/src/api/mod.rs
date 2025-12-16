//! Management API for providers, endpoints, and API keys.
//!
//! These APIs are meant for administrative use (with proper auth).
//! Routes:
//! - GET/POST /api/v1/providers
//! - GET/PUT/DELETE /api/v1/providers/{id}
//! - GET/POST /api/v1/endpoints
//! - GET/PUT/DELETE /api/v1/endpoints/{id}
//! - GET/POST /api/v1/keys
//! - GET/PUT/DELETE /api/v1/keys/{id}
//! - GET /api/v1/usage
//! - GET /api/v1/credits

mod handlers;
mod types;

pub use handlers::ManagementApi;
pub use types::*;
