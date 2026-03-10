//! Authentication HTTP routes.
//!
//! Provides endpoints for:
//! - Login (`POST /auth/login`)
//! - Logout (`POST /auth/logout`)
//! - Token refresh (`POST /auth/refresh`)
//! - Password reset (`POST /auth/password/reset`, `POST /auth/password/reset/confirm`)
//! - MFA (`POST /auth/mfa/verify`, `POST /auth/mfa/enable`, `POST /auth/mfa/disable`)

use axum::{extract::State, middleware, routing::post, Json, Router};
use orthic_telemetry::{debug_, error_, info_, warn_};
use serde::{Deserialize, Serialize};

use super::error::ApiError;
use super::extract::{AuthUser, ClientIp, UserAgent};
use super::rate_limit::{rate_limit_middleware, AuthRateLimiter};
use super::AppState;
use crate::auth::{
    LoginRequest as InternalLoginRequest, LoginResponse as InternalLoginResponse,
    PasswordResetConfirmRequest, PasswordResetRequest,
};
use crate::dto::UserInfoDto;
use crate::service::{
    LogoutRequest as LogoutDto, MfaVerifyFlowRequest as MfaVerifyDto, RefreshRequest as RefreshDto,
};

// ============================================================
// Helpers
// ============================================================

/// Validates email format with domain checking.
///
/// Performs basic email validation including:
/// - Must contain exactly one `@` symbol
/// - Local part must not be empty
/// - Domain must have at least one dot
/// - Domain parts must not be empty and must contain only valid characters
fn is_valid_email(email: &str) -> bool {
    // Split at @ - must have exactly one @
    let parts: Vec<&str> = email.split('@').collect();
    if parts.len() != 2 {
        return false;
    }

    let local = parts[0];
    let domain = parts[1];

    // Local part checks
    if local.is_empty() || local.len() > 64 {
        return false;
    }

    // Domain checks
    if domain.is_empty() || domain.len() > 255 {
        return false;
    }

    // Domain must have at least one dot (e.g., example.com)
    let domain_parts: Vec<&str> = domain.split('.').collect();
    if domain_parts.len() < 2 {
        return false;
    }

    // Each domain part must be non-empty and contain only valid characters
    for part in domain_parts {
        if part.is_empty() || part.len() > 63 {
            return false;
        }
        // Domain labels must start and end with alphanumeric
        let chars: Vec<char> = part.chars().collect();
        if !chars.first().map_or(false, |c| c.is_ascii_alphanumeric())
            || !chars.last().map_or(false, |c| c.is_ascii_alphanumeric())
        {
            return false;
        }
        // Only alphanumeric and hyphens allowed
        if !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return false;
        }
    }

    true
}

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
// Route Handlers
// ============================================================

/// Login handler.
async fn login_handler(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    UserAgent(ua): UserAgent,
    Json(request): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError> {
    debug_!(email = %request.email, ip = ?ip, "Login attempt");

    let internal_request = InternalLoginRequest {
        email: request.email.clone(),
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

    match &http_response {
        LoginResponse::Success { user, .. } => {
            info_!(user_id = %user.id, email = %user.email, "Login successful");
        }
        LoginResponse::MfaRequired { .. } => {
            debug_!(email = %request.email, "Login requires MFA");
        }
        LoginResponse::OrgSelectionRequired { organizations, .. } => {
            debug_!(email = %request.email, org_count = organizations.len(), "Login requires org selection");
        }
    }

    Ok(Json(http_response))
}

/// Logout handler.
async fn logout_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(request): Json<LogoutRequest>,
) -> Result<Json<LogoutResponse>, ApiError> {
    info_!(user_id = %claims.sub, all_devices = request.all_devices, "Logout request");

    let dto = LogoutDto {
        user_id: claims.sub.clone(),
        session_id: claims.sid,
        all_devices: request.all_devices,
    };

    state.auth_flow_service.logout(dto).await?;

    info_!(user_id = %claims.sub, "Logout successful");
    Ok(Json(LogoutResponse { success: true }))
}

/// Token refresh handler.
async fn refresh_handler(
    State(state): State<AppState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<RefreshResponse>, ApiError> {
    debug_!("Token refresh request");

    let dto = RefreshDto {
        refresh_token: request.refresh_token,
    };

    let result = state.auth_flow_service.refresh_token(dto).await?;

    debug_!("Token refresh successful");
    Ok(Json(RefreshResponse {
        access_token: result.access_token,
        refresh_token: result.refresh_token,
        expires_at: result.access_token_expires_at,
    }))
}

/// Password reset request handler.
async fn password_reset_request_handler(
    State(state): State<AppState>,
    Json(request): Json<PasswordResetRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    debug_!(email = %request.email, "Password reset requested");

    // Intentionally ignore: same response regardless of success/failure
    // to prevent user enumeration attacks.
    let _ = state.reset_service.request_reset(request).await;

    Ok(Json(serde_json::json!({
        "message": "If an account with that email exists, a password reset link has been sent."
    })))
}

/// Password reset confirm handler.
async fn password_reset_confirm_handler(
    State(state): State<AppState>,
    Json(request): Json<PasswordResetConfirmRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    debug_!("Password reset confirmation");

    state.reset_service.confirm_reset(request).await?;

    info_!("Password reset completed successfully");
    Ok(Json(serde_json::json!({
        "message": "Password has been reset successfully."
    })))
}

/// MFA verify handler.
async fn mfa_verify_handler(
    State(state): State<AppState>,
    Json(request): Json<MfaVerifyRequestBody>,
) -> Result<Json<LoginResponse>, ApiError> {
    debug_!("MFA verification attempt");

    let dto = MfaVerifyDto {
        mfa_token: request.mfa_token,
        code: request.code,
    };

    let result = state.auth_flow_service.verify_mfa(dto).await?;

    info_!(user_id = %result.user.id, "MFA verification successful");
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
async fn mfa_enable_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<MfaEnableResponse>, ApiError> {
    info_!(user_id = %claims.sub, "MFA setup initiated");

    let result = state.mfa_service.start_setup(&claims.sub).await?;

    info_!(user_id = %claims.sub, "MFA setup completed");
    Ok(Json(MfaEnableResponse {
        secret: result.secret,
        qr_code_url: result.qr_uri,
        recovery_codes: result.recovery_codes,
    }))
}

/// MFA disable handler.
async fn mfa_disable_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(request): Json<MfaDisableRequestBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    info_!(user_id = %claims.sub, "MFA disable requested");

    let disable_request = crate::auth::MfaDisableRequest {
        user_id: claims.sub.clone(),
        password: request.password,
    };

    state
        .mfa_service
        .disable_with_password(disable_request)
        .await?;

    info_!(user_id = %claims.sub, "MFA disabled successfully");
    Ok(Json(serde_json::json!({
        "message": "MFA has been disabled."
    })))
}

/// Register handler.
async fn register_handler(
    State(state): State<AppState>,
    Json(request): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>, ApiError> {
    use crate::auth::PasswordHasher;
    use crate::types::CreateUser;
    use orthic_common::ErrorCode;
    use orthic_storage::{WorkspaceChangeset, WorkspaceMemberChangeset};

    info_!(email = %request.email, "Registration attempt");

    // Validate email format
    if !is_valid_email(&request.email) {
        warn_!(email = %request.email, "Registration failed: invalid email format");
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Invalid email format",
        ));
    }

    // Check if user already exists
    if let Ok(Some(_)) = state.user_store.get_by_email(&request.email).await {
        warn_!(email = %request.email, "Registration failed: email already exists");
        return Err(ApiError::new(
            ErrorCode::USER_ALREADY_EXISTS,
            "User with this email already exists",
        ));
    }

    // Validate password strength
    let policy = crate::auth::PasswordPolicy::default();
    policy.validate(&request.password).map_err(|e| {
        warn_!(email = %request.email, "Registration failed: weak password");
        ApiError::new(ErrorCode::INVALID_PARAM, e.to_string())
    })?;

    // Hash password
    let hasher = PasswordHasher::new();
    let password_hash = hasher.hash(&request.password).map_err(|e| {
        error_!(error = %e, "Password hashing failed");
        ApiError::new(ErrorCode::INTERNAL, e.to_string())
    })?;

    // Create user
    let create = CreateUser {
        email: request.email.clone(),
        display_name: request.display_name.clone(),
        password_hash: Some(password_hash),
        locale: Some("en-US".to_string()),
        phone: None,
    };

    let user = state.user_store.create(create).await.map_err(|e| {
        error_!(error = %e, email = %request.email, "User creation failed");
        ApiError::new(ErrorCode::INTERNAL, e.to_string())
    })?;

    info_!(user_id = %user.id, email = %user.email, "User created");

    // Auto-verify email for now (in production, send verification email)
    if let Err(e) = state.user_store.verify_email(&user.id).await {
        error_!(user_id = %user.id, error = %e, "Failed to verify email during registration");
    }

    // Activate user
    if let Err(e) = state
        .user_store
        .update_status(&user.id, crate::types::UserStatus::Active)
        .await
    {
        error_!(user_id = %user.id, error = %e, "Failed to activate user during registration");
    }

    // === M2: Platform Organization + Personal Workspace ===

    // 1. Find Platform Organization
    let platform_org = state
        .org_store
        .get_platform_organization()
        .await
        .map_err(|e| {
            error_!(error = %e, "Failed to get platform organization");
            ApiError::new(
                ErrorCode::INTERNAL,
                format!("Failed to get platform org: {e}"),
            )
        })?;

    if let Some(org) = platform_org {
        debug_!(user_id = %user.id, org_id = %org.id, "Adding user to platform organization");

        // 2. Add user to Platform Organization as member
        if let Err(e) = state
            .org_store
            .add_member(&org.id, &user.id, "member", None)
            .await
        {
            warn_!(user_id = %user.id, org_id = %org.id, error = %e, "Failed to add user to platform org");
        }

        // 3. Create personal workspace
        let display_name = user
            .display_name
            .clone()
            .unwrap_or_else(|| "User".to_string());
        let workspace_name = format!("{}'s Workspace", display_name);
        let workspace_slug = format!("personal-{}", user.id.replace("usr_", ""));

        let workspace_changeset = WorkspaceChangeset::new()
            .organization_id(&org.id)
            .name(&workspace_name)
            .slug(&workspace_slug)
            .workspace_type("personal")
            .environment("production")
            .is_default(true)
            .creator_id(&user.id);

        if let Ok(workspace) = state
            .workspace_store
            .create_workspace(workspace_changeset)
            .await
        {
            info_!(user_id = %user.id, workspace_id = %workspace.id, "Personal workspace created");

            // 4. Add user as workspace owner
            let member_changeset = WorkspaceMemberChangeset::new()
                .workspace_id(&workspace.id)
                .user_id(&user.id)
                .role_id("role_ws_owner");

            if let Err(e) = state
                .workspace_store
                .add_workspace_member(member_changeset)
                .await
            {
                warn_!(user_id = %user.id, workspace_id = %workspace.id, error = %e, "Failed to add user as workspace owner");
            }
        }
    }

    info_!(user_id = %user.id, email = %user.email, "Registration successful");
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
pub fn auth_routes(state: AppState) -> Router {
    // 20 requests per minute per IP for auth endpoints
    let limiter = AuthRateLimiter::new(20, 60);

    Router::new()
        .route("/register", post(register_handler))
        .route("/login", post(login_handler))
        .route("/logout", post(logout_handler))
        .route("/refresh", post(refresh_handler))
        .route("/password/reset", post(password_reset_request_handler))
        .route(
            "/password/reset/confirm",
            post(password_reset_confirm_handler),
        )
        .route("/mfa/verify", post(mfa_verify_handler))
        .route("/mfa/enable", post(mfa_enable_handler))
        .route("/mfa/disable", post(mfa_disable_handler))
        .layer(middleware::from_fn_with_state(
            limiter,
            rate_limit_middleware,
        ))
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
