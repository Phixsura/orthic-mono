//! gRPC service layer for orthic-user.
//!
//! Provides gRPC endpoints for user authentication and management.
//!
//! # Authentication
//!
//! Protected endpoints require JWT authentication via the `authorization` metadata key:
//! ```text
//! authorization: Bearer <jwt_token>
//! ```
//!
//! # Feature Flag
//!
//! This module requires the `grpc` feature:
//!
//! ```toml
//! orthic-user = { version = "0.1", features = ["grpc"] }
//! ```

mod auth;
mod service;

pub use auth::{authenticate, authenticate_self, verify_self_access, AUTHORIZATION_KEY};

// Include generated protobuf code
pub mod proto {
    #![allow(clippy::all)]
    #![allow(missing_docs)]
    include!("gen/orthic.user.v1.rs");
}

pub use proto::user_service_server::{UserService, UserServiceServer};
pub use service::UserServiceImpl;

use std::sync::Arc;

use crate::auth::{JwtService, LoginService, MfaService, PasswordResetService, SessionService};
use crate::service::{AuthFlowService, ProfileService, SessionManagementService, UserAdminService};
use crate::store::{
    AuthAuditStore, MfaTokenStore, OrganizationStore, ResetTokenStore, SessionStore, UserStore,
};

/// gRPC service state.
#[derive(Clone)]
pub struct GrpcState<U, S, O, MT, RT, A>
where
    U: UserStore,
    S: SessionStore,
    O: OrganizationStore,
    MT: MfaTokenStore,
    RT: ResetTokenStore,
    A: AuthAuditStore,
{
    /// JWT service for token operations.
    pub jwt_service: Arc<JwtService>,

    /// User store.
    pub user_store: Arc<U>,

    /// Session store.
    pub session_store: Arc<S>,

    /// Organization store.
    pub org_store: Arc<O>,

    /// MFA token store.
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

    /// User admin service.
    pub user_admin_service: Arc<UserAdminService<U>>,

    /// Auth flow service.
    pub auth_flow_service: Arc<AuthFlowService<U, S, MT>>,
}

impl<U, S, O, MT, RT, A> GrpcState<U, S, O, MT, RT, A>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    /// Create a new gRPC state.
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
        let user_admin_service = Arc::new(UserAdminService::new(user_store.clone()));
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
            user_admin_service,
            auth_flow_service,
        }
    }

    /// Create a gRPC server for this state.
    pub fn into_server(self) -> UserServiceServer<UserServiceImpl<U, S, O, MT, RT, A>> {
        UserServiceServer::new(UserServiceImpl::new(self))
    }
}
