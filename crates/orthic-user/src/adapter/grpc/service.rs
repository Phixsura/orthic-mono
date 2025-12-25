//! gRPC UserService implementation.

use tonic::{Request, Response, Status};

use super::auth::{authenticate, authenticate_self};
use super::proto::*;
use super::GrpcState;
use crate::auth::{
    LoginRequest as InternalLoginRequest, PasswordResetConfirmRequest,
    PasswordResetRequest as InternalPasswordResetRequest,
};
use crate::service::{
    LogoutRequest as LogoutDto, MfaVerifyFlowRequest as MfaVerifyDto, RefreshRequest as RefreshDto,
};
use crate::dto::{
    ChangePasswordDto, CreateUserDto, DeleteUserDto, GetProfileDto, GetUserDto, ListSessionsDto,
    ListUsersDto, RevokeSessionDto, UpdateProfileDto, UpdateUserDto, UserInfoDto,
};
use crate::error::{AuthError, UserError};
use crate::store::{
    AuthAuditStore, MfaTokenStore, OrganizationStore, ResetTokenStore, SessionStore, UserStore,
};

/// UserService gRPC implementation.
pub struct UserServiceImpl<U, S, O, MT, RT, A>
where
    U: UserStore,
    S: SessionStore,
    O: OrganizationStore,
    MT: MfaTokenStore,
    RT: ResetTokenStore,
    A: AuthAuditStore,
{
    state: GrpcState<U, S, O, MT, RT, A>,
}

impl<U, S, O, MT, RT, A> UserServiceImpl<U, S, O, MT, RT, A>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    /// Create a new UserService implementation.
    pub fn new(state: GrpcState<U, S, O, MT, RT, A>) -> Self {
        Self { state }
    }

    /// Convert DTO to proto UserInfo.
    fn dto_to_proto(dto: UserInfoDto) -> UserInfo {
        UserInfo {
            id: dto.id,
            email: dto.email,
            email_verified: dto.email_verified,
            display_name: dto.display_name,
            avatar_url: dto.avatar_url,
            phone: dto.phone,
            phone_verified: dto.phone_verified,
            mfa_enabled: dto.mfa_enabled,
            locale: dto.locale,
            status: dto.status,
            created_at: dto.created_at,
            updated_at: dto.updated_at,
        }
    }

    /// Convert login UserInfo to proto UserInfo.
    fn login_user_to_proto(user: &crate::auth::UserInfo) -> UserInfo {
        UserInfo {
            id: user.id.clone(),
            email: user.email.clone(),
            email_verified: user.email_verified,
            display_name: user.display_name.clone(),
            avatar_url: user.avatar_url.clone(),
            phone: user.phone.clone(),
            phone_verified: user.phone_verified,
            mfa_enabled: user.mfa_enabled,
            locale: user.locale.clone(),
            status: user.status.clone(),
            created_at: user.created_at,
            updated_at: user.updated_at,
        }
    }

    /// Convert AuthError to tonic::Status.
    fn auth_error_to_status(err: AuthError) -> Status {
        match err {
            AuthError::InvalidCredentials => Status::unauthenticated("Invalid credentials"),
            AuthError::TokenExpired => Status::unauthenticated("Token expired"),
            AuthError::TokenInvalid(msg) => {
                Status::unauthenticated(format!("Invalid token: {}", msg))
            }
            AuthError::TokenRevoked => Status::unauthenticated("Token revoked"),
            AuthError::SessionNotFound(_) => Status::not_found("Session not found"),
            AuthError::SessionExpired => Status::unauthenticated("Session expired"),
            AuthError::AccountLocked(_) => Status::permission_denied("Account locked"),
            AuthError::AccountSuspended => Status::permission_denied("Account suspended"),
            AuthError::MfaRequired => Status::failed_precondition("MFA required"),
            AuthError::MfaInvalidCode => Status::invalid_argument("Invalid MFA code"),
            AuthError::MfaNotEnabled => Status::failed_precondition("MFA not enabled"),
            AuthError::MfaAlreadyEnabled => Status::already_exists("MFA already enabled"),
            AuthError::PasswordResetExpired | AuthError::InvalidResetToken => {
                Status::invalid_argument("Invalid or expired reset token")
            }
            AuthError::UserNotFound(_) => Status::not_found("User not found"),
            AuthError::Internal(msg) => Status::internal(msg),
            _ => Status::internal("Authentication error"),
        }
    }

    /// Convert UserError to tonic::Status.
    fn user_error_to_status(err: UserError) -> Status {
        match err {
            UserError::NotFound(id) => Status::not_found(format!("Not found: {}", id)),
            UserError::AlreadyExists(msg) => Status::already_exists(msg),
            UserError::NotAuthorized(msg) => Status::permission_denied(msg),
            UserError::InvalidData(msg) => Status::invalid_argument(msg),
            UserError::Database(msg) | UserError::Internal(msg) => Status::internal(msg),
            _ => Status::internal("User error"),
        }
    }
}

#[tonic::async_trait]
impl<U, S, O, MT, RT, A> user_service_server::UserService for UserServiceImpl<U, S, O, MT, RT, A>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    async fn login(
        &self,
        request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        let req = request.into_inner();

        let login_req = InternalLoginRequest {
            email: req.email.clone(),
            password: req.password,
            organization_id: None,
            ip_address: req.ip_address,
            user_agent: req.user_agent,
        };

        match self.state.login_service.login(login_req).await {
            Ok(crate::auth::LoginResponse::Success {
                access_token,
                refresh_token,
                expires_at,
                user,
                ..
            }) => {
                let response = LoginResponse {
                    result: Some(login_response::Result::Success(LoginSuccess {
                        tokens: Some(TokenPair {
                            access_token,
                            access_token_expires_at: expires_at,
                            refresh_token,
                            refresh_token_expires_at: expires_at + 7 * 24 * 60 * 60,
                        }),
                        user: Some(Self::login_user_to_proto(&user)),
                    })),
                };
                Ok(Response::new(response))
            }
            Ok(crate::auth::LoginResponse::MfaRequired {
                mfa_token, methods, ..
            }) => {
                let response = LoginResponse {
                    result: Some(login_response::Result::MfaRequired(MfaRequired {
                        mfa_token,
                        available_methods: methods,
                    })),
                };
                Ok(Response::new(response))
            }
            Ok(crate::auth::LoginResponse::OrgSelectionRequired { .. }) => Err(
                Status::failed_precondition("Organization selection required - use HTTP API"),
            ),
            Err(err) => Err(Self::auth_error_to_status(err)),
        }
    }

    async fn logout(
        &self,
        request: Request<LogoutRequest>,
    ) -> Result<Response<LogoutResponse>, Status> {
        let req = request.into_inner();

        // Get user_id from session (needed for revoke_all)
        let user_id = if req.revoke_all {
            let session = self
                .state
                .session_store
                .get_by_id(&req.session_id)
                .await
                .map_err(|e| Status::internal(e.to_string()))?
                .ok_or_else(|| Status::not_found("Session not found"))?;
            session.user_id
        } else {
            String::new() // Not needed for single session revoke
        };

        let dto = LogoutDto {
            user_id,
            session_id: Some(req.session_id),
            all_devices: req.revoke_all,
        };

        self.state
            .auth_flow_service
            .logout(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(LogoutResponse { success: true }))
    }

    async fn refresh_token(
        &self,
        request: Request<RefreshTokenRequest>,
    ) -> Result<Response<RefreshTokenResponse>, Status> {
        let req = request.into_inner();

        let dto = RefreshDto {
            refresh_token: req.refresh_token,
        };

        let result = self
            .state
            .auth_flow_service
            .refresh_token(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(RefreshTokenResponse {
            tokens: Some(TokenPair {
                access_token: result.access_token,
                access_token_expires_at: result.access_token_expires_at,
                refresh_token: result.refresh_token,
                refresh_token_expires_at: result.refresh_token_expires_at,
            }),
        }))
    }

    async fn verify_mfa(
        &self,
        request: Request<VerifyMfaRequest>,
    ) -> Result<Response<VerifyMfaResponse>, Status> {
        let req = request.into_inner();

        let dto = MfaVerifyDto {
            mfa_token: req.mfa_token,
            code: req.code,
        };

        let result = self
            .state
            .auth_flow_service
            .verify_mfa(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(VerifyMfaResponse {
            tokens: Some(TokenPair {
                access_token: result.tokens.access_token,
                access_token_expires_at: result.tokens.access_token_expires_at,
                refresh_token: result.tokens.refresh_token,
                refresh_token_expires_at: result.tokens.refresh_token_expires_at,
            }),
            user: Some(Self::dto_to_proto(result.user)),
        }))
    }

    async fn enable_mfa(
        &self,
        request: Request<EnableMfaRequest>,
    ) -> Result<Response<EnableMfaResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let result = self
            .state
            .mfa_service
            .start_setup(&req.user_id)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(EnableMfaResponse {
            secret: result.secret,
            qr_code_url: result.qr_uri,
            recovery_codes: result.recovery_codes,
        }))
    }

    async fn disable_mfa(
        &self,
        request: Request<DisableMfaRequest>,
    ) -> Result<Response<DisableMfaResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let disable_request = crate::auth::MfaDisableRequest {
            user_id: req.user_id.clone(),
            password: req.password.clone(),
        };

        self.state
            .mfa_service
            .disable_with_password(disable_request)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(DisableMfaResponse { success: true }))
    }

    async fn request_password_reset(
        &self,
        request: Request<RequestPasswordResetRequest>,
    ) -> Result<Response<RequestPasswordResetResponse>, Status> {
        let req = request.into_inner();

        let reset_req = InternalPasswordResetRequest { email: req.email };
        let _ = self.state.reset_service.request_reset(reset_req).await;

        Ok(Response::new(RequestPasswordResetResponse {
            success: true,
            message: "If the email exists, a reset link has been sent.".to_string(),
        }))
    }

    async fn confirm_password_reset(
        &self,
        request: Request<ConfirmPasswordResetRequest>,
    ) -> Result<Response<ConfirmPasswordResetResponse>, Status> {
        let req = request.into_inner();

        let confirm_req = PasswordResetConfirmRequest {
            token: req.token,
            new_password: req.new_password,
        };

        self.state
            .reset_service
            .confirm_reset(confirm_req)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(ConfirmPasswordResetResponse { success: true }))
    }

    // ========== Profile operations using ProfileService ==========

    async fn get_profile(
        &self,
        request: Request<GetProfileRequest>,
    ) -> Result<Response<GetProfileResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let dto = GetProfileDto {
            user_id: req.user_id.clone(),
        };

        let result = self
            .state
            .profile_service
            .get_profile(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(GetProfileResponse {
            user: Some(Self::dto_to_proto(result)),
        }))
    }

    async fn update_profile(
        &self,
        request: Request<UpdateProfileRequest>,
    ) -> Result<Response<UpdateProfileResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let dto = UpdateProfileDto {
            user_id: req.user_id.clone(),
            display_name: req.display_name.clone(),
            avatar_url: req.avatar_url.clone(),
            locale: req.locale.clone(),
        };

        let result = self
            .state
            .profile_service
            .update_profile(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(UpdateProfileResponse {
            user: Some(Self::dto_to_proto(result)),
        }))
    }

    async fn change_password(
        &self,
        request: Request<ChangePasswordRequest>,
    ) -> Result<Response<ChangePasswordResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let dto = ChangePasswordDto {
            user_id: req.user_id.clone(),
            current_password: req.current_password.clone(),
            new_password: req.new_password.clone(),
        };

        self.state
            .profile_service
            .change_password(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(ChangePasswordResponse { success: true }))
    }

    // ========== Session operations using SessionManagementService ==========

    async fn list_sessions(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let dto = ListSessionsDto {
            user_id: req.user_id.clone(),
            current_session_id: req.current_session_id.clone(),
        };

        let result = self
            .state
            .session_mgmt_service
            .list_sessions(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        let sessions: Vec<SessionInfo> = result
            .sessions
            .into_iter()
            .map(|s| SessionInfo {
                id: s.id,
                auth_method: s.auth_method,
                ip_address: s.ip_address,
                user_agent: s.user_agent,
                is_current: s.is_current,
                created_at: s.created_at,
                last_active_at: s.last_active_at,
                expires_at: s.expires_at,
            })
            .collect();

        Ok(Response::new(ListSessionsResponse { sessions }))
    }

    async fn revoke_session(
        &self,
        request: Request<RevokeSessionRequest>,
    ) -> Result<Response<RevokeSessionResponse>, Status> {
        let req = request.get_ref();

        // Authenticate and verify self-access
        authenticate_self(&self.state.jwt_service, &request, &req.user_id)?;

        let dto = RevokeSessionDto {
            user_id: req.user_id.clone(),
            session_id: req.session_id.clone(),
        };

        self.state
            .session_mgmt_service
            .revoke_session(dto)
            .await
            .map_err(Self::auth_error_to_status)?;

        Ok(Response::new(RevokeSessionResponse { success: true }))
    }

    // ========== Admin operations using UserAdminService ==========
    // Note: These require authentication. Admin role check should be added via RBAC.

    async fn get_user(
        &self,
        request: Request<GetUserRequest>,
    ) -> Result<Response<GetUserResponse>, Status> {
        // Authenticate (admin check can be added later via RBAC)
        authenticate(&self.state.jwt_service, &request)?;

        let req = request.into_inner();

        let dto = GetUserDto {
            user_id: req.user_id,
        };

        let result = self
            .state
            .user_admin_service
            .get_user(dto)
            .await
            .map_err(Self::user_error_to_status)?;

        Ok(Response::new(GetUserResponse {
            user: Some(Self::dto_to_proto(result)),
        }))
    }

    async fn list_users(
        &self,
        request: Request<ListUsersRequest>,
    ) -> Result<Response<ListUsersResponse>, Status> {
        // Authenticate (admin check can be added later via RBAC)
        authenticate(&self.state.jwt_service, &request)?;

        let req = request.into_inner();

        let dto = ListUsersDto {
            page: req.page.max(1) as u32,
            page_size: req.page_size.clamp(1, 100) as u32,
            organization_id: None,
            status: req.status,
            search: req.search,
        };

        let result = self
            .state
            .user_admin_service
            .list_users(dto)
            .await
            .map_err(Self::user_error_to_status)?;

        let users: Vec<UserInfo> = result.users.into_iter().map(Self::dto_to_proto).collect();

        Ok(Response::new(ListUsersResponse {
            users,
            total: result.total as i32,
            page: result.page as i32,
            page_size: result.page_size as i32,
        }))
    }

    async fn create_user(
        &self,
        request: Request<CreateUserRequest>,
    ) -> Result<Response<CreateUserResponse>, Status> {
        // Authenticate (admin check can be added later via RBAC)
        authenticate(&self.state.jwt_service, &request)?;

        let req = request.into_inner();

        let dto = CreateUserDto {
            email: req.email,
            password: req.password,
            display_name: req.display_name,
            locale: req.locale,
        };

        let result = self
            .state
            .user_admin_service
            .create_user(dto)
            .await
            .map_err(Self::user_error_to_status)?;

        Ok(Response::new(CreateUserResponse {
            user: Some(Self::dto_to_proto(result)),
        }))
    }

    async fn update_user(
        &self,
        request: Request<UpdateUserRequest>,
    ) -> Result<Response<UpdateUserResponse>, Status> {
        // Authenticate (admin check can be added later via RBAC)
        authenticate(&self.state.jwt_service, &request)?;

        let req = request.into_inner();

        let dto = UpdateUserDto {
            user_id: req.user_id,
            display_name: req.display_name,
            avatar_url: req.avatar_url,
            locale: req.locale,
            status: req.status,
        };

        let result = self
            .state
            .user_admin_service
            .update_user(dto)
            .await
            .map_err(Self::user_error_to_status)?;

        Ok(Response::new(UpdateUserResponse {
            user: Some(Self::dto_to_proto(result)),
        }))
    }

    async fn delete_user(
        &self,
        request: Request<DeleteUserRequest>,
    ) -> Result<Response<DeleteUserResponse>, Status> {
        // Authenticate (admin check can be added later via RBAC)
        authenticate(&self.state.jwt_service, &request)?;

        let req = request.into_inner();

        let dto = DeleteUserDto {
            user_id: req.user_id,
        };

        self.state
            .user_admin_service
            .delete_user(dto)
            .await
            .map_err(Self::user_error_to_status)?;

        Ok(Response::new(DeleteUserResponse { success: true }))
    }
}
