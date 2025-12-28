//! Middleware for orthic-console HTTP service.
//!
//! Provides:
//! - JWT authentication
//! - Organization context extraction
//! - Request logging and tracing

pub mod auth;

pub use auth::{
    auth_middleware, require_auth_middleware, require_org_middleware, Claims, JwtValidator,
    OrgContext, UserContext,
};
