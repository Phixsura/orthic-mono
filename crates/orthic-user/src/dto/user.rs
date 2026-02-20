//! User admin DTOs.

use serde::{Deserialize, Serialize};

use super::UserInfoDto;

// ============================================================
// Get User
// ============================================================

/// Get user request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetUserDto {
    /// User ID.
    pub user_id: String,
}

// ============================================================
// List Users
// ============================================================

/// List users request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListUsersDto {
    /// Page number (1-indexed).
    pub page: i64,

    /// Page size.
    pub page_size: i64,

    /// Filter by organization ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,

    /// Filter by status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,

    /// Search by email or display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
}

/// List users response DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListUsersResultDto {
    pub users: Vec<UserInfoDto>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

// ============================================================
// Create User
// ============================================================

/// Create user request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateUserDto {
    /// Email address.
    pub email: String,

    /// Password.
    pub password: String,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    /// Locale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

// ============================================================
// Update User
// ============================================================

/// Update user request DTO (admin).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateUserDto {
    /// User ID.
    pub user_id: String,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    /// Avatar URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,

    /// Locale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,

    /// Status (active, suspended, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

// ============================================================
// Delete User
// ============================================================

/// Delete user request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteUserDto {
    /// User ID.
    pub user_id: String,
}
