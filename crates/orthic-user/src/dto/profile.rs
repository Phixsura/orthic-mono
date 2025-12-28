//! User profile DTOs.

use serde::{Deserialize, Serialize};

// ============================================================
// Get Profile
// ============================================================

/// Get profile request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetProfileDto {
    /// User ID.
    pub user_id: String,
}

// ============================================================
// Update Profile
// ============================================================

/// Update profile request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProfileDto {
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
}

// ============================================================
// Change Password
// ============================================================

/// Change password request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordDto {
    /// User ID.
    pub user_id: String,

    /// Current password.
    pub current_password: String,

    /// New password.
    pub new_password: String,
}
