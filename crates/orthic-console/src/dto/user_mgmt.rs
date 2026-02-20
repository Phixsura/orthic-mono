//! User management DTOs.
//!
//! Request and response types for user management API endpoints:
//! - List users
//! - Invite user
//! - Update user role
//! - Update user status

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================================
// User DTOs
// ============================================================================

/// User response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UserResponse {
    /// User ID.
    pub id: String,
    /// User email.
    pub email: String,
    /// Display name.
    pub name: Option<String>,
    /// User role (admin, editor, viewer).
    pub role: String,
    /// User status (active, inactive, invited).
    pub status: String,
    /// Avatar URL.
    pub avatar_url: Option<String>,
    /// Last login timestamp.
    pub last_login_at: Option<DateTime<Utc>>,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
    /// Last updated timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Paginated user list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UserListResponse {
    /// List of users.
    pub users: Vec<UserResponse>,
    /// Total number of users.
    pub total: i64,
    /// Current page (1-based).
    pub page: i64,
    /// Items per page.
    pub per_page: i64,
    /// Total number of pages.
    pub total_pages: i64,
}

/// Query parameters for listing users.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListUsersParams {
    /// Search term (name or email).
    pub search: Option<String>,
    /// Filter by role.
    pub role: Option<String>,
    /// Filter by status.
    pub status: Option<String>,
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

// ============================================================================
// Invite DTOs
// ============================================================================

/// Invite user request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct InviteUserRequest {
    /// Email address to invite.
    pub email: String,
    /// Role to assign (admin, editor, viewer).
    pub role: String,
}

/// Invite user response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct InviteUserResponse {
    /// Whether the invitation was sent.
    pub success: bool,
    /// Status message.
    pub message: String,
    /// Invite ID for tracking.
    pub invite_id: Option<String>,
}

// ============================================================================
// Update DTOs
// ============================================================================

/// Update user role request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateUserRoleRequest {
    /// New role (admin, editor, viewer).
    pub role: String,
}

/// Update user status request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateUserStatusRequest {
    /// New status (active, inactive).
    pub status: String,
}

/// Generic user action response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UserActionResponse {
    /// Whether the action succeeded.
    pub success: bool,
    /// Status message.
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_users_params_deserialize() {
        let json = r#"{"search":"alice","role":"admin","page":1,"per_page":20}"#;
        let params: ListUsersParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.search, Some("alice".to_string()));
        assert_eq!(params.role, Some("admin".to_string()));
        assert_eq!(params.page, Some(1));
    }

    #[test]
    fn test_invite_user_request_deserialize() {
        let json = r#"{"email":"bob@example.com","role":"editor"}"#;
        let req: InviteUserRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.email, "bob@example.com");
        assert_eq!(req.role, "editor");
    }

    #[test]
    fn test_update_user_role_request_deserialize() {
        let json = r#"{"role":"admin"}"#;
        let req: UpdateUserRoleRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.role, "admin");
    }

    #[test]
    fn test_update_user_status_request_deserialize() {
        let json = r#"{"status":"inactive"}"#;
        let req: UpdateUserStatusRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.status, "inactive");
    }

    #[test]
    fn test_user_list_response_serialize() {
        let resp = UserListResponse {
            users: vec![],
            total: 0,
            page: 1,
            per_page: 20,
            total_pages: 0,
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"users\""));
        assert!(json.contains("\"total\""));
        assert!(json.contains("\"page\""));
        assert!(json.contains("\"per_page\""));
        assert!(json.contains("\"total_pages\""));
    }
}
