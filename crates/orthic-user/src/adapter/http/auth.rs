//! Authentication HTTP routes.
//!
//! Provides endpoints for:
//! - Login (`POST /auth/login`)
//! - Logout (`POST /auth/logout`)
//! - Token refresh (`POST /auth/refresh`)
//! - Password reset (`POST /auth/password/reset`, `POST /auth/password/reset/confirm`)
//! - MFA (`POST /auth/mfa/verify`, `POST /auth/mfa/enable`, `POST /auth/mfa/disable`)

use axum::{extract::State, routing::post, Json, Router};
use serde::{Deserialize, Serialize};

use super::error::ApiError;
use super::extract::{AuthUser, ClientIp, UserAgent};
use super::AppState;
use crate::auth::{
    LoginRequest as InternalLoginRequest, LoginResponse as InternalLoginResponse,
    PasswordResetConfirmRequest, PasswordResetRequest,
};
use crate::dto::UserInfoDto;
use crate::service::{
    LogoutRequest as LogoutDto, MfaVerifyFlowRequest as MfaVerifyDto,
    RefreshRequest as RefreshDto,
};
use crate::store::{
    AuthAuditStore, MfaTokenStore, OrganizationStore, ResetTokenStore, SessionStore, UserStore,
};

// ============================================================
// Request/Response Types
// ============================================================

/// Login request.
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    /// User email.
    pub email: String,

    /// User password.
    pub password: String,

    /// Optional organization ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
}

/// Login response.
#[derive(Debug, Serialize)]
#[serde(tag = "status")]
#[allow(clippy::large_enum_variant)]
pub enum LoginResponse {
    /// Login successful.
    #[serde(rename = "success")]
    Success {
        access_token: String,
        refresh_token: String,
        expires_at: i64,
        refresh_expires_at: i64,
        user: UserInfoDto,
        #[serde(skip_serializing_if = "Option::is_none")]
        organization: Option<OrgInfo>,
    },

    /// MFA required.
    #[serde(rename = "mfa_required")]
    MfaRequired {
        mfa_token: String,
        methods: Vec<String>,
        expires_at: i64,
    },

    /// Organization selection required.
    #[serde(rename = "org_selection_required")]
    OrgSelectionRequired {
        selection_token: String,
        organizations: Vec<OrgInfo>,
        expires_at: i64,
    },
}

/// Organization info in responses.
#[derive(Debug, Serialize)]
pub struct OrgInfo {
    pub id: String,
    pub name: String,
    pub role: String,
}

/// Logout request.
#[derive(Debug, Deserialize)]
pub struct LogoutRequest {
    /// Optional: logout from all devices.
    #[serde(default)]
    pub all_devices: bool,
}

/// Logout response.
#[derive(Debug, Serialize)]
pub struct LogoutResponse {
    pub success: bool,
}

/// Token refresh request.
#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    /// Refresh token.
    pub refresh_token: String,
}

/// Token refresh response.
#[derive(Debug, Serialize)]
pub struct RefreshResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
}

/// MFA verification request.
#[derive(Debug, Deserialize)]
pub struct MfaVerifyRequestBody {
    /// MFA token from login response.
    pub mfa_token: String,

    /// TOTP code.
    pub code: String,
}

/// MFA enable response.
#[derive(Debug, Serialize)]
pub struct MfaEnableResponse {
    /// Secret key for TOTP (base32 encoded).
    pub secret: String,

    /// QR code URL for authenticator apps.
    pub qr_code_url: String,

    /// Recovery codes.
    pub recovery_codes: Vec<String>,
}

/// MFA disable request.
#[derive(Debug, Deserialize)]
pub struct MfaDisableRequestBody {
    /// Current password for verification.
    pub password: String,
}

/// Register request.
#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    /// User email.
    pub email: String,

    /// User password.
    pub password: String,

    /// Optional display name.
    #[serde(default)]
    pub display_name: Option<String>,
}

/// Register response.
#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    /// Whether registration was successful.
    pub success: bool,

    /// User ID.
    pub user_id: String,

    /// User email.
    pub email: String,

    /// Message.
    pub message: String,
}

// ============================================================
// Route Handlers (thin wrappers)
// ============================================================

/// Login handler.
async fn login_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    ClientIp(ip): ClientIp,
    UserAgent(ua): UserAgent,
    Json(request): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let internal_request = InternalLoginRequest {
        email: request.email,
        password: request.password,
        organization_id: request.organization_id,
        ip_address: ip,
        user_agent: ua,
    };

    let response = state.login_service.login(internal_request).await?;

    let http_response = match response {
        InternalLoginResponse::Success {
            access_token,
            refresh_token,
            expires_at,
            refresh_expires_at,
            user,
            organization,
        } => LoginResponse::Success {
            access_token,
            refresh_token,
            expires_at,
            refresh_expires_at,
            user,
            organization: organization.map(|o| OrgInfo {
                id: o.id,
                name: o.name,
                role: o.role,
            }),
        },
        InternalLoginResponse::MfaRequired {
            mfa_token,
            methods,
            expires_at,
        } => LoginResponse::MfaRequired {
            mfa_token,
            methods,
            expires_at,
        },
        InternalLoginResponse::OrgSelectionRequired {
            selection_token,
            organizations,
            expires_at,
        } => LoginResponse::OrgSelectionRequired {
            selection_token,
            organizations: organizations
                .into_iter()
                .map(|o| OrgInfo {
                    id: o.id,
                    name: o.name,
                    role: o.role,
                })
                .collect(),
            expires_at,
        },
    };

    Ok(Json(http_response))
}

/// Logout handler.
async fn logout_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
    Json(request): Json<LogoutRequest>,
) -> Result<Json<LogoutResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = LogoutDto {
        user_id: claims.sub,
        session_id: claims.sid,
        all_devices: request.all_devices,
    };

    state.auth_flow_service.logout(dto).await?;

    Ok(Json(LogoutResponse { success: true }))
}

/// Token refresh handler.
async fn refresh_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<RefreshResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = RefreshDto {
        refresh_token: request.refresh_token,
    };

    let result = state.auth_flow_service.refresh_token(dto).await?;

    Ok(Json(RefreshResponse {
        access_token: result.access_token,
        refresh_token: result.refresh_token,
        expires_at: result.access_token_expires_at,
    }))
}

/// Password reset request handler.
async fn password_reset_request_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    Json(request): Json<PasswordResetRequest>,
) -> Result<Json<serde_json::Value>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let _ = state.reset_service.request_reset(request).await;

    Ok(Json(serde_json::json!({
        "message": "If an account with that email exists, a password reset link has been sent."
    })))
}

/// Password reset confirm handler.
async fn password_reset_confirm_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    Json(request): Json<PasswordResetConfirmRequest>,
) -> Result<Json<serde_json::Value>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    state.reset_service.confirm_reset(request).await?;

    Ok(Json(serde_json::json!({
        "message": "Password has been reset successfully."
    })))
}

/// MFA verify handler.
async fn mfa_verify_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    Json(request): Json<MfaVerifyRequestBody>,
) -> Result<Json<LoginResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = MfaVerifyDto {
        mfa_token: request.mfa_token,
        code: request.code,
    };

    let result = state.auth_flow_service.verify_mfa(dto).await?;

    Ok(Json(LoginResponse::Success {
        access_token: result.tokens.access_token,
        refresh_token: result.tokens.refresh_token,
        expires_at: result.tokens.access_token_expires_at,
        refresh_expires_at: result.tokens.refresh_token_expires_at,
        user: result.user,
        organization: None,
    }))
}

/// MFA setup handler.
async fn mfa_enable_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
) -> Result<Json<MfaEnableResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let result = state.mfa_service.start_setup(&claims.sub).await?;

    Ok(Json(MfaEnableResponse {
        secret: result.secret,
        qr_code_url: result.qr_uri,
        recovery_codes: result.recovery_codes,
    }))
}

/// MFA disable handler.
async fn mfa_disable_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
    Json(request): Json<MfaDisableRequestBody>,
) -> Result<Json<serde_json::Value>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let disable_request = crate::auth::MfaDisableRequest {
        user_id: claims.sub,
        password: request.password,
    };

    state
        .mfa_service
        .disable_with_password(disable_request)
        .await?;

    Ok(Json(serde_json::json!({
        "message": "MFA has been disabled."
    })))
}

/// Register handler.
async fn register_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    Json(request): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    use crate::auth::PasswordHasher;
    use crate::types::CreateUser;

    // Validate email format
    if !request.email.contains('@') {
        return Err(ApiError::new("invalid_email", "Invalid email format"));
    }

    // Check if user already exists
    if let Ok(Some(_)) = state.user_store.get_by_email(&request.email).await {
        return Err(ApiError::new("user_exists", "User with this email already exists"));
    }

    // Hash password
    let hasher = PasswordHasher::new();
    let password_hash = hasher
        .hash(&request.password)
        .map_err(|e| ApiError::new("password_error", e.to_string()))?;

    // Create user
    let create = CreateUser {
        email: request.email.clone(),
        display_name: request.display_name.clone(),
        password_hash: Some(password_hash),
        locale: Some("en-US".to_string()),
        phone: None,
    };

    let user = state
        .user_store
        .create(create)
        .await
        .map_err(|e| ApiError::new("create_error", e.to_string()))?;

    // Auto-verify email for now (in production, send verification email)
    let _ = state.user_store.verify_email(&user.id).await;

    // Activate user
    let _ = state
        .user_store
        .update_status(&user.id, crate::types::UserStatus::Active)
        .await;

    Ok(Json(RegisterResponse {
        success: true,
        user_id: user.id,
        email: user.email,
        message: "Registration successful. You can now log in.".to_string(),
    }))
}

// ============================================================
// Router
// ============================================================

/// Build auth routes.
pub fn auth_routes<U, S, O, MT, RT, A>(state: AppState<U, S, O, MT, RT, A>) -> Router
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/register", post(register_handler::<U, S, O, MT, RT, A>))
        .route("/login", post(login_handler::<U, S, O, MT, RT, A>))
        .route("/logout", post(logout_handler::<U, S, O, MT, RT, A>))
        .route("/refresh", post(refresh_handler::<U, S, O, MT, RT, A>))
        .route(
            "/password/reset",
            post(password_reset_request_handler::<U, S, O, MT, RT, A>),
        )
        .route(
            "/password/reset/confirm",
            post(password_reset_confirm_handler::<U, S, O, MT, RT, A>),
        )
        .route(
            "/mfa/verify",
            post(mfa_verify_handler::<U, S, O, MT, RT, A>),
        )
        .route(
            "/mfa/enable",
            post(mfa_enable_handler::<U, S, O, MT, RT, A>),
        )
        .route(
            "/mfa/disable",
            post(mfa_disable_handler::<U, S, O, MT, RT, A>),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_login_request_deserialization() {
        let json = r#"{"email":"test@example.com","password":"secret123"}"#;
        let request: LoginRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.email, "test@example.com");
        assert_eq!(request.password, "secret123");
        assert!(request.organization_id.is_none());
    }

    #[test]
    fn test_login_response_success_serialization() {
        let response = LoginResponse::Success {
            access_token: "access_123".to_string(),
            refresh_token: "refresh_456".to_string(),
            expires_at: 1234567890,
            refresh_expires_at: 1235172690,
            user: UserInfoDto {
                id: "usr_123".to_string(),
                email: "test@example.com".to_string(),
                email_verified: true,
                display_name: Some("Test User".to_string()),
                avatar_url: None,
                phone: None,
                phone_verified: false,
                mfa_enabled: false,
                locale: "en".to_string(),
                status: "active".to_string(),
                created_at: 1234567890,
                updated_at: 1234567890,
            },
            organization: Some(OrgInfo {
                id: "org_456".to_string(),
                name: "Acme Corp".to_string(),
                role: "admin".to_string(),
            }),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"status\":\"success\""));
        assert!(json.contains("access_123"));
        assert!(json.contains("org_456"));
    }

    #[test]
    fn test_login_response_mfa_serialization() {
        let response = LoginResponse::MfaRequired {
            mfa_token: "mfa_token_123".to_string(),
            methods: vec!["totp".to_string()],
            expires_at: 1234567890,
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"status\":\"mfa_required\""));
        assert!(json.contains("mfa_token_123"));
    }

    #[test]
    fn test_logout_request_default() {
        let json = r#"{}"#;
        let request: LogoutRequest = serde_json::from_str(json).unwrap();
        assert!(!request.all_devices);
    }

    #[test]
    fn test_refresh_request() {
        let json = r#"{"refresh_token":"refresh_abc"}"#;
        let request: RefreshRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.refresh_token, "refresh_abc");
    }
}
