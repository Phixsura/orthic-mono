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
    MfaTokenStore, OrganizationStore, SessionStore, UserStore,
};

/// gRPC service state.
///
/// Uses dynamic dispatch for store traits to simplify the API.
#[derive(Clone)]
pub struct GrpcState {
    /// JWT service for token operations.
    pub jwt_service: Arc<JwtService>,

    /// User store.
    pub user_store: Arc<dyn UserStore>,

    /// Session store.
    pub session_store: Arc<dyn SessionStore>,

    /// Organization store.
    pub org_store: Arc<dyn OrganizationStore>,

    /// MFA token store.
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

    /// User admin service.
    pub user_admin_service: Arc<UserAdminService>,

    /// Auth flow service.
    pub auth_flow_service: Arc<AuthFlowService>,
}

impl GrpcState {
    /// Create a new gRPC state.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        jwt_service: Arc<JwtService>,
        user_store: Arc<dyn UserStore>,
        session_store: Arc<dyn SessionStore>,
        org_store: Arc<dyn OrganizationStore>,
        mfa_token_store: Arc<dyn MfaTokenStore>,
        session_service: Arc<SessionService>,
        login_service: Arc<LoginService>,
        mfa_service: Arc<MfaService>,
        reset_service: Arc<PasswordResetService>,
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
    pub fn into_server(self) -> UserServiceServer<UserServiceImpl> {
        UserServiceServer::new(UserServiceImpl::new(self))
    }
}
