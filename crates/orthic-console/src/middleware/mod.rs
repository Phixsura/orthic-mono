//! Middleware for orthic-console HTTP service.
//!
//! Provides:
//! - JWT authentication
//! - Organization context extraction
//! - Workspace context extraction
//! - Workspace ID extractors (compile-time safe)
//! - Request logging and tracing with LogId

pub mod audit;
pub mod auth;
pub mod workspace;

pub use audit::audit_middleware;
pub use auth::{
    auth_middleware, encode_token, request_logging_middleware, require_auth_middleware,
    require_org_middleware, require_workspace_middleware, Claims, JwtValidator, OrgContext,
    RequestLogId, UserContext, WorkspaceContext,
};
pub use workspace::{FallbackWorkspaceId, StrictWorkspaceId};
