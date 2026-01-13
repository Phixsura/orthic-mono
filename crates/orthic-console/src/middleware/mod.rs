//! Middleware for orthic-console HTTP service.
//!
//! Provides:
//! - JWT authentication
//! - Organization context extraction
//! - Workspace context extraction
//! - Request logging and tracing with LogId

pub mod auth;

pub use auth::{
    auth_middleware, request_logging_middleware, require_auth_middleware, require_org_middleware,
    require_workspace_middleware, Claims, JwtValidator, OrgContext, RequestLogId, UserContext,
    WorkspaceContext,
};
