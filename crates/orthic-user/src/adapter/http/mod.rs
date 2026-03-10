//! HTTP service layer for orthic-user.
//!
//! Provides RESTful API endpoints using axum:
//! - `/auth/*` - Authentication endpoints
//! - `/users/*` - User management endpoints
//! - `/organizations/*` - Organization endpoints (re-exported from org module)
//! - `/health`, `/ready` - Health check endpoints
//!
//! # Feature Flag
//!
//! This module requires the `http` feature:
//!
//! ```toml
//! orthic-user = { version = "0.1", features = ["http"] }
//! ```

mod auth;
mod error;
mod extract;
mod health;
pub mod metrics;
pub mod middleware;
mod openapi;
mod organizations;
pub mod rate_limit;
mod sso;
mod users;
mod workspaces;

pub use auth::auth_routes;
pub use error::ApiError;
pub use extract::{AuthUser, ClientIp, OptionalAuthUser, UserAgent};
pub use health::{health_routes, HealthStatus, ReadyStatus};
pub use metrics::{init_metrics, metrics_routes};
pub use middleware::{
    auth_middleware, request_logging_middleware, require_auth_middleware, RequestLogId,
};
pub use openapi::openapi_routes;
pub use organizations::organizations_routes;
pub use sso::sso_routes;
pub use users::users_routes;
pub use workspaces::workspaces_routes;

use std::sync::Arc;

use axum::{middleware as axum_middleware, Router};
use http::{header, Method};
use tower_http::cors::{Any, CorsLayer};

use crate::auth::{JwtService, LoginService, MfaService, PasswordResetService, SessionService};
use crate::service::{AuthFlowService, ProfileService, SessionManagementService};
use crate::store::{MfaTokenStore, OrganizationStore, SessionStore, UserStore};
use orthic_storage::{EncryptionService, WorkspaceStore};
use sqlx::PgPool;

/// Application state shared across all routes.
///
/// Uses trait objects for all stores and services, eliminating generic parameters.
/// This provides:
/// - Simpler API for consumers
/// - Easier testing with mock implementations
/// - Reduced compile times
#[derive(Clone)]
pub struct AppState {
    /// JWT service for token validation.
    pub jwt_service: Arc<JwtService>,

    /// User store.
    pub user_store: Arc<dyn UserStore>,

    /// Session store.
    pub session_store: Arc<dyn SessionStore>,

    /// Organization store.
    pub org_store: Arc<dyn OrganizationStore>,

    /// Workspace store (from orthic-storage).
    pub workspace_store: Arc<WorkspaceStore>,

    /// MFA token store (for temporary MFA tokens).
    pub mfa_token_store: Arc<dyn MfaTokenStore>,

    /// Session service.
    pub session_service: Arc<SessionService>,

    /// Login service.
    pub login_service: Arc<LoginService>,

    /// MFA service.
    pub mfa_service: Arc<MfaService>,

    /// Password reset service.
    pub reset_service: Arc<PasswordResetService>,

    /// Profile service.
    pub profile_service: Arc<ProfileService>,

    /// Session management service.
    pub session_mgmt_service: Arc<SessionManagementService>,

    /// Auth flow service.
    pub auth_flow_service: Arc<AuthFlowService>,

    /// Encryption service for sensitive data (SSO secrets, etc.).
    /// None if encryption is disabled.
    pub encryption: Option<Arc<EncryptionService>>,

    /// Database connection pool (for health checks).
    pub pool: PgPool,

    /// Environment name (e.g., "production", "development").
    pub env: String,

    /// Allowed CORS origins.
    pub cors_origins: Vec<String>,
}

impl AppState {
    /// Create a new application state.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        jwt_service: Arc<JwtService>,
        user_store: Arc<dyn UserStore>,
        session_store: Arc<dyn SessionStore>,
        org_store: Arc<dyn OrganizationStore>,
        workspace_store: Arc<WorkspaceStore>,
        mfa_token_store: Arc<dyn MfaTokenStore>,
        session_service: Arc<SessionService>,
        login_service: Arc<LoginService>,
        mfa_service: Arc<MfaService>,
        reset_service: Arc<PasswordResetService>,
        encryption: Option<Arc<EncryptionService>>,
        pool: PgPool,
        env: String,
        cors_origins: Vec<String>,
    ) -> Self {
        // Create derived services
        let profile_service = Arc::new(ProfileService::new(user_store.clone()));
        let session_mgmt_service = Arc::new(SessionManagementService::new(
            session_store.clone(),
            session_service.clone(),
        ));
        let auth_flow_service = Arc::new(AuthFlowService::new(
            jwt_service.clone(),
            user_store.clone(),
            session_store.clone(),
            session_service.clone(),
            mfa_service.clone(),
            mfa_token_store.clone(),
        ));

        Self {
            jwt_service,
            user_store,
            session_store,
            org_store,
            workspace_store,
            mfa_token_store,
            session_service,
            login_service,
            mfa_service,
            reset_service,
            profile_service,
            session_mgmt_service,
            auth_flow_service,
            encryption,
            pool,
            env,
            cors_origins,
        }
    }
}

/// Build the complete router with all routes.
///
/// # Example
///
/// ```ignore
/// use orthic_user::http::{build_router, AppState};
///
/// let state = AppState::new(/* ... */);
/// let app = build_router(state);
///
/// // Run with axum
/// let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
/// axum::serve(listener, app).await?;
/// ```
pub fn build_router(state: AppState) -> Router {
    let jwt_service = state.jwt_service.clone();

    // Protected routes - require authentication
    // Nested under /api/iam for unified gateway routing
    let protected_routes = Router::new()
        .nest("/api/iam/users", users_routes(state.clone()))
        .nest(
            "/api/iam/organizations",
            organizations_routes(state.clone()),
        )
        .nest(
            "/api/iam/organizations/{org_id}/sso",
            sso_routes(state.clone()),
        )
        .nest("/api/iam/workspaces", workspaces_routes(state.clone()))
        .layer(axum_middleware::from_fn_with_state(
            jwt_service.clone(),
            require_auth_middleware,
        ));

    // Public routes with optional auth (injects claims if token present)
    // Nested under /api/iam for unified gateway routing
    let public_routes = Router::new()
        .nest("/api/iam/auth", auth_routes(state.clone()))
        .layer(axum_middleware::from_fn_with_state(
            jwt_service,
            auth_middleware,
        ));

    // CORS layer - expose X-Log-Id header for request tracing
    // Use configured origins when available; fall back to Any only in development
    let cors = if state.cors_origins.is_empty() {
        if state.env == "production" {
            tracing::error!("CORS: no origins configured in production - refusing to start with allow_origin(Any)");
            panic!("cors_origins must be configured in production");
        }
        if state.env != "development" {
            tracing::warn!("CORS: no origins configured, allowing all origins. Set cors_origins in production!");
        }
        CorsLayer::new().allow_origin(Any)
    } else {
        let origins: Vec<http::HeaderValue> = state
            .cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new().allow_origin(origins)
    }
    .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        .expose_headers([header::HeaderName::from_static("x-log-id")]);

    Router::new()
        .merge(health_routes(state))
        .merge(metrics_routes())
        .merge(openapi_routes())
        .merge(public_routes)
        .merge(protected_routes)
        // Apply CORS layer
        .layer(cors)
        // Apply request logging middleware to all routes
        .layer(axum_middleware::from_fn(request_logging_middleware))
}

/// HTTP service configuration.
#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Listen address.
    pub listen_addr: String,

    /// Enable CORS.
    pub enable_cors: bool,

    /// Allowed CORS origins.
    pub cors_origins: Vec<String>,

    /// Request timeout in seconds.
    pub request_timeout_secs: u64,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            listen_addr: "0.0.0.0:3000".to_string(),
            enable_cors: true,
            cors_origins: vec!["http://localhost:3000".to_string()],
            request_timeout_secs: 30,
        }
    }
}
