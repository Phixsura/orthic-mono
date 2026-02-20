//! OpenAPI documentation for orthic-user API.
//!
//! Provides:
//! - OpenAPI 3.1 specification at `/api-docs/openapi.json`
//! - Swagger UI at `/swagger-ui/`
//!
//! # Feature Flag
//!
//! This module requires the `http` feature.

// All types and functions in this module are used by utoipa macros for OpenAPI schema generation.
// They appear as "dead code" to the compiler but are used at compile-time by procedural macros.
#![allow(dead_code)]

use axum::Router;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_swagger_ui::SwaggerUi;

// ============================================================
// Schema Types (for OpenAPI documentation)
// ============================================================

/// Login request body.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "email": "user@example.com",
    "password": "SecurePassword123!",
    "organization_id": null
}))]
pub struct LoginRequest {
    /// User email address.
    pub email: String,
    /// User password.
    pub password: String,
    /// Optional organization ID to log into.
    pub organization_id: Option<String>,
}

/// Successful login response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "status": "success",
    "access_token": "eyJhbGciOiJIUzI1NiIs...",
    "refresh_token": "eyJhbGciOiJIUzI1NiIs...",
    "expires_at": 1735689600,
    "refresh_expires_at": 1736294400,
    "user": {
        "id": "usr_abc123",
        "email": "user@example.com",
        "email_verified": true,
        "display_name": "John Doe",
        "mfa_enabled": false,
        "locale": "en-US",
        "status": "active"
    }
}))]
pub struct LoginSuccessResponse {
    /// Response status.
    pub status: String,
    /// JWT access token.
    pub access_token: String,
    /// JWT refresh token.
    pub refresh_token: String,
    /// Access token expiration (Unix timestamp).
    pub expires_at: i64,
    /// Refresh token expiration (Unix timestamp).
    pub refresh_expires_at: i64,
    /// User information.
    pub user: UserInfo,
    /// Current organization (if any).
    pub organization: Option<OrgInfo>,
}

/// MFA required response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "status": "mfa_required",
    "mfa_token": "mfa_xyz789...",
    "methods": ["totp"],
    "expires_at": 1735689600
}))]
pub struct MfaRequiredResponse {
    /// Response status.
    pub status: String,
    /// Temporary MFA token.
    pub mfa_token: String,
    /// Available MFA methods.
    pub methods: Vec<String>,
    /// MFA token expiration.
    pub expires_at: i64,
}

/// User information.
#[derive(utoipa::ToSchema)]
pub struct UserInfo {
    /// User ID (prefixed with `usr_`).
    pub id: String,
    /// User email.
    pub email: String,
    /// Whether email is verified.
    pub email_verified: bool,
    /// Display name.
    pub display_name: Option<String>,
    /// Avatar URL.
    pub avatar_url: Option<String>,
    /// Phone number (E.164 format).
    pub phone: Option<String>,
    /// Whether phone is verified.
    pub phone_verified: bool,
    /// Whether MFA is enabled.
    pub mfa_enabled: bool,
    /// Locale (e.g., "en-US").
    pub locale: String,
    /// Account status.
    pub status: String,
}

/// Organization information.
#[derive(utoipa::ToSchema)]
pub struct OrgInfo {
    /// Organization ID (prefixed with `org_`).
    pub id: String,
    /// Organization name.
    pub name: String,
    /// User's role in the organization.
    pub role: String,
}

/// Register request body.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "email": "newuser@example.com",
    "password": "SecurePassword123!",
    "display_name": "New User"
}))]
pub struct RegisterRequest {
    /// User email.
    pub email: String,
    /// User password (min 8 chars, must contain uppercase, lowercase, digit, special char).
    pub password: String,
    /// Optional display name.
    pub display_name: Option<String>,
}

/// Register response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "success": true,
    "user_id": "usr_abc123",
    "email": "newuser@example.com",
    "message": "Registration successful. You can now log in."
}))]
pub struct RegisterResponse {
    /// Whether registration succeeded.
    pub success: bool,
    /// New user ID.
    pub user_id: String,
    /// User email.
    pub email: String,
    /// Status message.
    pub message: String,
}

/// Logout request body.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "all_devices": false
}))]
pub struct LogoutRequest {
    /// If true, logout from all devices.
    pub all_devices: bool,
}

/// Token refresh request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "refresh_token": "eyJhbGciOiJIUzI1NiIs..."
}))]
pub struct RefreshRequest {
    /// Refresh token.
    pub refresh_token: String,
}

/// Token refresh response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "access_token": "eyJhbGciOiJIUzI1NiIs...",
    "refresh_token": "eyJhbGciOiJIUzI1NiIs...",
    "expires_at": 1735689600
}))]
pub struct RefreshResponse {
    /// New access token.
    pub access_token: String,
    /// New refresh token.
    pub refresh_token: String,
    /// New expiration time.
    pub expires_at: i64,
}

/// Password reset request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "email": "user@example.com"
}))]
pub struct PasswordResetRequest {
    /// Email address for password reset.
    pub email: String,
}

/// Password reset confirm request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "token": "reset_token_abc123",
    "new_password": "NewSecurePassword456!"
}))]
pub struct PasswordResetConfirmRequest {
    /// Reset token from email.
    pub token: String,
    /// New password.
    pub new_password: String,
}

/// MFA verification request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "mfa_token": "mfa_xyz789...",
    "code": "123456"
}))]
pub struct MfaVerifyRequest {
    /// MFA token from login response.
    pub mfa_token: String,
    /// TOTP code.
    pub code: String,
}

/// MFA enable response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "secret": "JBSWY3DPEHPK3PXP",
    "qr_code_url": "otpauth://totp/Orthic:user@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Orthic",
    "recovery_codes": ["abc123", "def456", "ghi789"]
}))]
pub struct MfaEnableResponse {
    /// Base32-encoded TOTP secret.
    pub secret: String,
    /// QR code URL for authenticator apps.
    pub qr_code_url: String,
    /// Recovery codes (store securely).
    pub recovery_codes: Vec<String>,
}

/// MFA disable request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "password": "CurrentPassword123!"
}))]
pub struct MfaDisableRequest {
    /// Current password for verification.
    pub password: String,
}

/// User profile response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "id": "usr_abc123",
    "email": "user@example.com",
    "email_verified": true,
    "display_name": "John Doe",
    "phone": "+1234567890",
    "phone_verified": true,
    "mfa_enabled": false,
    "locale": "en-US",
    "created_at": "2024-01-01T00:00:00Z",
    "updated_at": "2024-01-15T12:30:00Z"
}))]
pub struct UserProfileResponse {
    pub id: String,
    pub email: String,
    pub email_verified: bool,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub mfa_enabled: bool,
    pub locale: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Update profile request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "display_name": "Jane Doe",
    "locale": "zh-CN"
}))]
pub struct UpdateProfileRequest {
    /// New display name.
    pub display_name: Option<String>,
    /// New avatar URL.
    pub avatar_url: Option<String>,
    /// New locale.
    pub locale: Option<String>,
}

/// Change password request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "current_password": "OldPassword123!",
    "new_password": "NewPassword456!"
}))]
pub struct ChangePasswordRequest {
    /// Current password.
    pub current_password: String,
    /// New password.
    pub new_password: String,
}

/// Session information.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "id": "sess_abc123",
    "auth_method": "password",
    "ip_address": "192.168.1.1",
    "user_agent": "Mozilla/5.0",
    "is_current": true,
    "created_at": "2024-01-01T00:00:00Z",
    "last_active_at": "2024-01-15T12:30:00Z",
    "expires_at": "2024-01-22T00:00:00Z"
}))]
pub struct SessionInfo {
    pub id: String,
    pub auth_method: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub is_current: bool,
    pub created_at: String,
    pub last_active_at: String,
    pub expires_at: String,
}

/// List sessions response.
#[derive(utoipa::ToSchema)]
pub struct ListSessionsResponse {
    pub sessions: Vec<SessionInfo>,
}

/// Create organization request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "name": "Acme Corp",
    "description": "Building amazing products"
}))]
pub struct CreateOrganizationRequest {
    /// Organization name.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
}

/// Organization response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "id": "org_abc123",
    "name": "Acme Corp",
    "description": "Building amazing products",
    "type": "team",
    "created_at": "2024-01-01T00:00:00Z"
}))]
pub struct OrganizationResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    #[schema(rename = "type")]
    pub org_type: String,
    pub created_at: String,
}

/// Member information.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "user_id": "usr_abc123",
    "email": "member@example.com",
    "display_name": "Team Member",
    "role": "member",
    "joined_at": "2024-01-01T00:00:00Z"
}))]
pub struct MemberInfo {
    pub user_id: String,
    pub email: String,
    pub display_name: Option<String>,
    pub role: String,
    pub joined_at: String,
}

/// Invitation information.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "code": "inv_abc123",
    "role": "member",
    "email": "invite@example.com",
    "expires_at": "2024-01-08T00:00:00Z",
    "uses": 0,
    "max_uses": 1
}))]
pub struct InvitationInfo {
    pub code: String,
    pub role: String,
    pub email: Option<String>,
    pub expires_at: String,
    pub uses: i32,
    pub max_uses: Option<i32>,
}

/// Error response.
#[derive(utoipa::ToSchema)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

/// Error detail.
///
/// Error codes follow the pattern: HTTPSSSEE where:
/// - HTTP = HTTP status code (e.g., 400, 401, 403, 404, 500)
/// - SSS = Service code (001 = auth, 002 = user, 003 = org)
/// - EE = Error number within service
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "code": 4010101,
    "message": "Invalid credentials"
}))]
pub struct ErrorDetail {
    /// Error code (e.g., 4010101 = 401 + auth service + error 01).
    pub code: i32,
    /// Error message.
    pub message: String,
}

/// Health check response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "status": "healthy",
    "version": "0.1.0"
}))]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

/// Generic success message.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "message": "Operation completed successfully."
}))]
pub struct MessageResponse {
    pub message: String,
}

// ============================================================
// Security Scheme
// ============================================================

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .description(Some("JWT Bearer token from login"))
                        .build(),
                ),
            );
        }
    }
}

// ============================================================
// OpenAPI Specification
// ============================================================

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Orthic User API",
        version = "0.1.0",
        description = "User authentication, authorization, and organization management API for the Orthic platform.",
        contact(
            name = "Orthic Team",
            email = "support@orthic.io"
        ),
        license(
            name = "MIT OR Apache-2.0"
        )
    ),
    servers(
        (url = "http://localhost:3000", description = "Local development"),
        (url = "https://api.orthic.io", description = "Production")
    ),
    tags(
        (name = "auth", description = "Authentication endpoints"),
        (name = "users", description = "User management endpoints"),
        (name = "organizations", description = "Organization management endpoints"),
        (name = "health", description = "Health check endpoints")
    ),
    paths(
        // Auth endpoints
        auth_register,
        auth_login,
        auth_logout,
        auth_refresh,
        auth_password_reset,
        auth_password_reset_confirm,
        auth_mfa_verify,
        auth_mfa_enable,
        auth_mfa_disable,
        // User endpoints
        users_get_profile,
        users_update_profile,
        users_change_password,
        users_list_sessions,
        users_revoke_session,
        // Organization endpoints
        orgs_create,
        orgs_list,
        orgs_get,
        orgs_update,
        orgs_delete,
        orgs_list_members,
        orgs_add_member,
        orgs_remove_member,
        orgs_update_member_role,
        orgs_create_invitation,
        orgs_list_invitations,
        orgs_revoke_invitation,
        orgs_accept_invitation,
        orgs_switch,
        // Health endpoints
        health_check,
        ready_check,
    ),
    components(
        schemas(
            LoginRequest, LoginSuccessResponse, MfaRequiredResponse,
            RegisterRequest, RegisterResponse,
            LogoutRequest, RefreshRequest, RefreshResponse,
            PasswordResetRequest, PasswordResetConfirmRequest,
            MfaVerifyRequest, MfaEnableResponse, MfaDisableRequest,
            UserInfo, OrgInfo,
            UserProfileResponse, UpdateProfileRequest, ChangePasswordRequest,
            SessionInfo, ListSessionsResponse,
            CreateOrganizationRequest, OrganizationResponse,
            MemberInfo, InvitationInfo,
            ErrorResponse, ErrorDetail,
            HealthResponse, MessageResponse,
        )
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

// ============================================================
// Path Operations
// ============================================================

/// Register a new user
#[utoipa::path(
    post,
    path = "/auth/register",
    tag = "auth",
    request_body = RegisterRequest,
    responses(
        (status = 200, description = "Registration successful", body = RegisterResponse),
        (status = 400, description = "Invalid request", body = ErrorResponse),
        (status = 409, description = "User already exists", body = ErrorResponse)
    )
)]
pub async fn auth_register() {}

/// Login with email and password
#[utoipa::path(
    post,
    path = "/auth/login",
    tag = "auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login successful or MFA required", body = LoginSuccessResponse),
        (status = 401, description = "Invalid credentials", body = ErrorResponse),
        (status = 403, description = "Account locked or suspended", body = ErrorResponse)
    )
)]
pub async fn auth_login() {}

/// Logout current session
#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    request_body = LogoutRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Logged out successfully", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn auth_logout() {}

/// Refresh access token
#[utoipa::path(
    post,
    path = "/auth/refresh",
    tag = "auth",
    request_body = RefreshRequest,
    responses(
        (status = 200, description = "Token refreshed", body = RefreshResponse),
        (status = 401, description = "Invalid refresh token", body = ErrorResponse)
    )
)]
pub async fn auth_refresh() {}

/// Request password reset
#[utoipa::path(
    post,
    path = "/auth/password/reset",
    tag = "auth",
    request_body = PasswordResetRequest,
    responses(
        (status = 200, description = "Reset email sent (if account exists)", body = MessageResponse)
    )
)]
pub async fn auth_password_reset() {}

/// Confirm password reset
#[utoipa::path(
    post,
    path = "/auth/password/reset/confirm",
    tag = "auth",
    request_body = PasswordResetConfirmRequest,
    responses(
        (status = 200, description = "Password reset successful", body = MessageResponse),
        (status = 400, description = "Invalid or expired token", body = ErrorResponse)
    )
)]
pub async fn auth_password_reset_confirm() {}

/// Verify MFA code
#[utoipa::path(
    post,
    path = "/auth/mfa/verify",
    tag = "auth",
    request_body = MfaVerifyRequest,
    responses(
        (status = 200, description = "MFA verified, login complete", body = LoginSuccessResponse),
        (status = 401, description = "Invalid MFA code", body = ErrorResponse)
    )
)]
pub async fn auth_mfa_verify() {}

/// Enable MFA for current user
#[utoipa::path(
    post,
    path = "/auth/mfa/enable",
    tag = "auth",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "MFA setup initiated", body = MfaEnableResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn auth_mfa_enable() {}

/// Disable MFA for current user
#[utoipa::path(
    post,
    path = "/auth/mfa/disable",
    tag = "auth",
    request_body = MfaDisableRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "MFA disabled", body = MessageResponse),
        (status = 401, description = "Unauthorized or wrong password", body = ErrorResponse)
    )
)]
pub async fn auth_mfa_disable() {}

/// Get current user profile
#[utoipa::path(
    get,
    path = "/users/me",
    tag = "users",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "User profile", body = UserProfileResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn users_get_profile() {}

/// Update current user profile
#[utoipa::path(
    put,
    path = "/users/me",
    tag = "users",
    request_body = UpdateProfileRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Profile updated", body = UserProfileResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn users_update_profile() {}

/// Change password
#[utoipa::path(
    put,
    path = "/users/me/password",
    tag = "users",
    request_body = ChangePasswordRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Password changed", body = MessageResponse),
        (status = 401, description = "Wrong current password", body = ErrorResponse)
    )
)]
pub async fn users_change_password() {}

/// List user sessions
#[utoipa::path(
    get,
    path = "/users/me/sessions",
    tag = "users",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of sessions", body = ListSessionsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn users_list_sessions() {}

/// Revoke a session
#[utoipa::path(
    delete,
    path = "/users/me/sessions/{session_id}",
    tag = "users",
    params(
        ("session_id" = String, Path, description = "Session ID to revoke")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Session revoked", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Session not found", body = ErrorResponse)
    )
)]
pub async fn users_revoke_session() {}

/// Create a new organization
#[utoipa::path(
    post,
    path = "/organizations",
    tag = "organizations",
    request_body = CreateOrganizationRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Organization created", body = OrganizationResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn orgs_create() {}

/// List user's organizations
#[utoipa::path(
    get,
    path = "/organizations",
    tag = "organizations",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of organizations", body = Vec<OrganizationResponse>),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn orgs_list() {}

/// Get organization details
#[utoipa::path(
    get,
    path = "/organizations/{org_id}",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Organization details", body = OrganizationResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Organization not found", body = ErrorResponse)
    )
)]
pub async fn orgs_get() {}

/// Update organization
#[utoipa::path(
    put,
    path = "/organizations/{org_id}",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    request_body = CreateOrganizationRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Organization updated", body = OrganizationResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed", body = ErrorResponse)
    )
)]
pub async fn orgs_update() {}

/// Delete organization
#[utoipa::path(
    delete,
    path = "/organizations/{org_id}",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Organization deleted", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed (must be owner)", body = ErrorResponse)
    )
)]
pub async fn orgs_delete() {}

/// List organization members
#[utoipa::path(
    get,
    path = "/organizations/{org_id}/members",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of members", body = Vec<MemberInfo>),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not a member", body = ErrorResponse)
    )
)]
pub async fn orgs_list_members() {}

/// Add member to organization
#[utoipa::path(
    post,
    path = "/organizations/{org_id}/members",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    request_body = inline(AddMemberRequest),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Member added", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed", body = ErrorResponse)
    )
)]
pub async fn orgs_add_member() {}

/// Add member request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "user_id": "usr_abc123",
    "role": "member"
}))]
pub struct AddMemberRequest {
    pub user_id: String,
    pub role: String,
}

/// Remove member from organization
#[utoipa::path(
    delete,
    path = "/organizations/{org_id}/members/{user_id}",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID"),
        ("user_id" = String, Path, description = "User ID to remove")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Member removed", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed (cannot remove owner)", body = ErrorResponse)
    )
)]
pub async fn orgs_remove_member() {}

/// Update member role
#[utoipa::path(
    put,
    path = "/organizations/{org_id}/members/{user_id}/role",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID"),
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = inline(UpdateRoleRequest),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Role updated", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed", body = ErrorResponse)
    )
)]
pub async fn orgs_update_member_role() {}

/// Update role request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "role": "admin"
}))]
pub struct UpdateRoleRequest {
    pub role: String,
}

/// Create invitation
#[utoipa::path(
    post,
    path = "/organizations/{org_id}/invitations",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    request_body = inline(CreateInvitationRequest),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Invitation created", body = InvitationInfo),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed", body = ErrorResponse)
    )
)]
pub async fn orgs_create_invitation() {}

/// Create invitation request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "role": "member",
    "email": "invite@example.com",
    "max_uses": 1
}))]
pub struct CreateInvitationRequest {
    pub role: String,
    pub email: Option<String>,
    pub max_uses: Option<i32>,
}

/// List invitations
#[utoipa::path(
    get,
    path = "/organizations/{org_id}/invitations",
    tag = "organizations",
    params(
        ("org_id" = String, Path, description = "Organization ID")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of invitations", body = Vec<InvitationInfo>),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not allowed", body = ErrorResponse)
    )
)]
pub async fn orgs_list_invitations() {}

/// Revoke invitation
#[utoipa::path(
    delete,
    path = "/organizations/invitations/{code}",
    tag = "organizations",
    params(
        ("code" = String, Path, description = "Invitation code")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Invitation revoked", body = MessageResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Invitation not found", body = ErrorResponse)
    )
)]
pub async fn orgs_revoke_invitation() {}

/// Accept invitation
#[utoipa::path(
    post,
    path = "/organizations/invitations/accept",
    tag = "organizations",
    request_body = inline(AcceptInvitationRequest),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Invitation accepted", body = OrganizationResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 400, description = "Invalid or expired invitation", body = ErrorResponse)
    )
)]
pub async fn orgs_accept_invitation() {}

/// Accept invitation request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "invitation_code": "inv_abc123"
}))]
pub struct AcceptInvitationRequest {
    pub invitation_code: String,
}

/// Switch organization
#[utoipa::path(
    post,
    path = "/organizations/switch",
    tag = "organizations",
    request_body = inline(SwitchOrganizationRequest),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Organization switched, new tokens issued", body = LoginSuccessResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Not a member of target organization", body = ErrorResponse)
    )
)]
pub async fn orgs_switch() {}

/// Switch organization request.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "organization_id": "org_abc123"
}))]
pub struct SwitchOrganizationRequest {
    pub organization_id: String,
}

/// Health check
#[utoipa::path(
    get,
    path = "/health",
    tag = "health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse)
    )
)]
pub async fn health_check() {}

/// Readiness check
#[utoipa::path(
    get,
    path = "/ready",
    tag = "health",
    responses(
        (status = 200, description = "Service is ready", body = HealthResponse),
        (status = 503, description = "Service not ready", body = HealthResponse)
    )
)]
pub async fn ready_check() {}

// ============================================================
// Router
// ============================================================

/// Build OpenAPI documentation routes.
///
/// Routes:
/// - `GET /swagger-ui/` - Swagger UI
/// - `GET /api-docs/openapi.json` - OpenAPI JSON specification
pub fn openapi_routes() -> Router {
    SwaggerUi::new("/swagger-ui")
        .url("/api-docs/openapi.json", ApiDoc::openapi())
        .into()
}
