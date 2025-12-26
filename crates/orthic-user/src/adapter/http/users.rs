//! User management HTTP routes.
//!
//! Provides endpoints for:
//! - Current user profile (`GET /users/me`, `PUT /users/me`)
//! - Password change (`PUT /users/me/password`)
//! - Sessions (`GET /users/me/sessions`, `DELETE /users/me/sessions/:id`)

use axum::{
    extract::{Path, State},
    routing::{delete, get, put},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::error::ApiError;
use super::extract::AuthUser;
use super::AppState;
use crate::dto::{
    ChangePasswordDto, GetProfileDto, ListSessionsDto, RevokeSessionDto, SessionInfoDto,
    UpdateProfileDto, UserInfoDto,
};
use crate::store::{
    AuthAuditStore, MfaTokenStore, OrganizationStore, ResetTokenStore, SessionStore, UserStore,
};

// ============================================================
// Request/Response Types (HTTP layer only)
// ============================================================

/// Current user profile response.
#[derive(Debug, Serialize)]
pub struct UserProfileResponse {
    pub id: String,
    pub email: String,
    pub email_verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub mfa_enabled: bool,
    pub locale: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<UserInfoDto> for UserProfileResponse {
    fn from(dto: UserInfoDto) -> Self {
        Self {
            id: dto.id,
            email: dto.email,
            email_verified: dto.email_verified,
            display_name: dto.display_name,
            avatar_url: dto.avatar_url,
            phone: dto.phone,
            phone_verified: dto.phone_verified,
            mfa_enabled: dto.mfa_enabled,
            locale: dto.locale,
            created_at: DateTime::from_timestamp(dto.created_at, 0)
                .unwrap_or_else(Utc::now)
                .to_rfc3339(),
            updated_at: DateTime::from_timestamp(dto.updated_at, 0)
                .unwrap_or_else(Utc::now)
                .to_rfc3339(),
        }
    }
}

/// Update user profile request.
#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

/// Change password request.
#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    /// Current password.
    pub current_password: String,

    /// New password.
    pub new_password: String,
}

/// Session info response.
#[derive(Debug, Serialize)]
pub struct SessionInfo {
    pub id: String,
    pub auth_method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    pub is_current: bool,
    pub created_at: String,
    pub last_active_at: String,
    pub expires_at: String,
}

impl From<SessionInfoDto> for SessionInfo {
    fn from(dto: SessionInfoDto) -> Self {
        Self {
            id: dto.id,
            auth_method: dto.auth_method,
            ip_address: dto.ip_address,
            user_agent: dto.user_agent,
            is_current: dto.is_current,
            created_at: DateTime::from_timestamp(dto.created_at, 0)
                .unwrap_or_else(Utc::now)
                .to_rfc3339(),
            last_active_at: DateTime::from_timestamp(dto.last_active_at, 0)
                .unwrap_or_else(Utc::now)
                .to_rfc3339(),
            expires_at: DateTime::from_timestamp(dto.expires_at, 0)
                .unwrap_or_else(Utc::now)
                .to_rfc3339(),
        }
    }
}

/// List sessions response.
#[derive(Debug, Serialize)]
pub struct ListSessionsResponse {
    pub sessions: Vec<SessionInfo>,
}

// ============================================================
// Route Handlers (thin wrappers)
// ============================================================

/// Get current user profile.
async fn get_profile_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
) -> Result<Json<UserProfileResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = GetProfileDto {
        user_id: claims.sub,
    };

    let result = state.profile_service.get_profile(dto).await?;

    Ok(Json(UserProfileResponse::from(result)))
}

/// Update current user profile.
async fn update_profile_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
    Json(request): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfileResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = UpdateProfileDto {
        user_id: claims.sub,
        display_name: request.display_name,
        avatar_url: request.avatar_url,
        locale: request.locale,
    };

    let result = state.profile_service.update_profile(dto).await?;

    Ok(Json(UserProfileResponse::from(result)))
}

/// Change password.
async fn change_password_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = ChangePasswordDto {
        user_id: claims.sub,
        current_password: request.current_password,
        new_password: request.new_password,
    };

    state.profile_service.change_password(dto).await?;

    Ok(Json(serde_json::json!({
        "message": "Password changed successfully."
    })))
}

/// List user sessions.
async fn list_sessions_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ListSessionsResponse>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = ListSessionsDto {
        user_id: claims.sub,
        current_session_id: claims.sid,
    };

    let result = state.session_mgmt_service.list_sessions(dto).await?;

    let sessions: Vec<SessionInfo> = result
        .sessions
        .into_iter()
        .map(SessionInfo::from)
        .collect();

    Ok(Json(ListSessionsResponse { sessions }))
}

/// Revoke a session.
async fn revoke_session_handler<U, S, O, MT, RT, A>(
    State(state): State<AppState<U, S, O, MT, RT, A>>,
    AuthUser(claims): AuthUser,
    Path(session_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    let dto = RevokeSessionDto {
        user_id: claims.sub,
        session_id,
    };

    state.session_mgmt_service.revoke_session(dto).await?;

    Ok(Json(serde_json::json!({
        "message": "Session revoked successfully."
    })))
}

// ============================================================
// Router
// ============================================================

/// Build users routes.
///
/// Routes:
/// - `GET /me` - Get current user profile
/// - `PUT /me` - Update current user profile
/// - `PUT /me/password` - Change password
/// - `GET /me/sessions` - List user sessions
/// - `DELETE /me/sessions/:id` - Revoke a session
pub fn users_routes<U, S, O, MT, RT, A>(state: AppState<U, S, O, MT, RT, A>) -> Router
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    O: OrganizationStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
    RT: ResetTokenStore + Clone + Send + Sync + 'static,
    A: AuthAuditStore + Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/me", get(get_profile_handler::<U, S, O, MT, RT, A>))
        .route("/me", put(update_profile_handler::<U, S, O, MT, RT, A>))
        .route(
            "/me/password",
            put(change_password_handler::<U, S, O, MT, RT, A>),
        )
        .route(
            "/me/sessions",
            get(list_sessions_handler::<U, S, O, MT, RT, A>),
        )
        .route(
            "/me/sessions/{session_id}",
            delete(revoke_session_handler::<U, S, O, MT, RT, A>),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_profile_response_serialization() {
        let response = UserProfileResponse {
            id: "usr_123".to_string(),
            email: "test@example.com".to_string(),
            email_verified: true,
            display_name: Some("Test User".to_string()),
            avatar_url: None,
            phone: Some("+1234567890".to_string()),
            phone_verified: true,
            mfa_enabled: false,
            locale: "en-US".to_string(),
            created_at: "2024-01-01T00:00:00Z".to_string(),
            updated_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("usr_123"));
        assert!(json.contains("test@example.com"));
        assert!(!json.contains("avatar_url")); // None should be skipped
    }

    #[test]
    fn test_update_profile_request() {
        let json = r#"{"display_name":"New Name","locale":"zh-CN"}"#;
        let request: UpdateProfileRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.display_name, Some("New Name".to_string()));
        assert_eq!(request.locale, Some("zh-CN".to_string()));
        assert!(request.avatar_url.is_none());
    }

    #[test]
    fn test_change_password_request() {
        let json = r#"{"current_password":"old123","new_password":"new456"}"#;
        let request: ChangePasswordRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.current_password, "old123");
        assert_eq!(request.new_password, "new456");
    }

    #[test]
    fn test_session_info_serialization() {
        let session = SessionInfo {
            id: "sess_123".to_string(),
            auth_method: "password".to_string(),
            ip_address: Some("192.168.1.1".to_string()),
            user_agent: Some("Mozilla/5.0".to_string()),
            is_current: true,
            created_at: "2024-01-01T00:00:00Z".to_string(),
            last_active_at: "2024-01-01T12:00:00Z".to_string(),
            expires_at: "2024-01-08T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&session).unwrap();
        assert!(json.contains("sess_123"));
        assert!(json.contains("is_current"));
    }
}
