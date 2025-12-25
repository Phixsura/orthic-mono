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
mod users;

pub use auth::auth_routes;
pub use error::ApiError;
pub use extract::{AuthUser, ClientIp, OptionalAuthUser, UserAgent};
pub use health::{health_routes, HealthStatus, ReadyStatus};
pub use metrics::{init_metrics, metrics_routes};
pub use middleware::{auth_middleware, require_auth_middleware};
pub use users::users_routes;

use std::sync::Arc;

use axum::{middleware as axum_middleware, Router};

use crate::auth::{JwtService, LoginService, MfaService, PasswordResetService, SessionService};
use crate::service::{AuthFlowService, ProfileService, SessionManagementService};
use crate::store::{
    AuthAuditStore, MfaTokenStore, OrganizationStore, ResetTokenStore, SessionStore, UserStore,
};

/// Application state shared across all routes.
#[derive(Clone)]
pub struct AppState<U, S, O, MT, RT, A>
where
    U: UserStore,
    S: SessionStore,
    O: OrganizationStore,
    MT: MfaTokenStore,
    RT: ResetTokenStore,
    A: AuthAuditStore,
{
    /// JWT service for token validation.
    pub jwt_service: Arc<JwtService>,

    /// User store.
    pub user_store: Arc<U>,

    /// Session store.
    pub session_store: Arc<S>,

    /// Organization store.
    pub org_store: Arc<O>,

    /// MFA token store (for temporary MFA tokens).
    pub mfa_token_store: Arc<MT>,

    /// Session service.
    pub session_service: Arc<SessionService<S>>,

    /// Login service.
    pub login_service: Arc<LoginService<U, S, O, MT, A>>,

    /// MFA service.
    pub mfa_service: Arc<MfaService<U>>,

    /// Password reset service.
    pub reset_service: Arc<PasswordResetService<U, S, RT>>,

    /// Profile service.
    pub profile_service: Arc<ProfileService<U>>,

    /// Session management service.
    pub session_mgmt_service: Arc<SessionManagementService<S>>,

    /// Auth flow service.
    pub auth_flow_service: Arc<AuthFlowService<U, S, MT>>,
}

impl<U, S, O, MT, RT, A> AppState<U, S, O, MT, RT, A>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    /// Create a new application state.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        jwt_service: Arc<JwtService>,
        user_store: Arc<U>,
        session_store: Arc<S>,
        org_store: Arc<O>,
        mfa_token_store: Arc<MT>,
        session_service: Arc<SessionService<S>>,
        login_service: Arc<LoginService<U, S, O, MT, A>>,
        mfa_service: Arc<MfaService<U>>,
        reset_service: Arc<PasswordResetService<U, S, RT>>,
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
            mfa_token_store,
            session_service,
            login_service,
            mfa_service,
            reset_service,
            profile_service,
            session_mgmt_service,
            auth_flow_service,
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
pub fn build_router<U, S, O, MT, RT, A>(state: AppState<U, S, O, MT, RT, A>) -> Router
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let jwt_service = state.jwt_service.clone();

    // Protected routes - require authentication
    let protected_routes = Router::new()
        .nest("/users", users_routes(state.clone()))
        .layer(axum_middleware::from_fn_with_state(
            jwt_service.clone(),
            require_auth_middleware,
        ));

    // Public routes with optional auth (injects claims if token present)
    let public_routes = Router::new()
        .nest("/auth", auth_routes(state))
        .layer(axum_middleware::from_fn_with_state(
            jwt_service,
            auth_middleware,
        ));

    Router::new()
        .merge(health_routes())
        .merge(metrics_routes())
        .merge(public_routes)
        .merge(protected_routes)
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
