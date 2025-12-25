//! Authentication DTOs.
//!
//! Shared types used by service layer and adapters.

use serde::{Deserialize, Serialize};

use crate::types::User;

// ============================================================
// Token Types
// ============================================================

/// Token pair response DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenPairDto {
    /// Access token.
    pub access_token: String,

    /// Access token expiration (Unix timestamp).
    pub access_token_expires_at: i64,

    /// Refresh token.
    pub refresh_token: String,

    /// Refresh token expiration (Unix timestamp).
    pub refresh_token_expires_at: i64,
}

// ============================================================
// User Info (shared response type)
// ============================================================

/// User information DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfoDto {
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
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<User> for UserInfoDto {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            email: user.email,
            email_verified: user.email_verified,
            display_name: user.display_name,
            avatar_url: user.avatar_url,
            phone: user.phone,
            phone_verified: user.phone_verified,
            mfa_enabled: user.mfa_enabled,
            locale: user.locale,
            status: user.status.as_str().to_string(),
            created_at: user.created_at.timestamp(),
            updated_at: user.updated_at.timestamp(),
        }
    }
}

impl From<&User> for UserInfoDto {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.clone(),
            email: user.email.clone(),
            email_verified: user.email_verified,
            display_name: user.display_name.clone(),
            avatar_url: user.avatar_url.clone(),
            phone: user.phone.clone(),
            phone_verified: user.phone_verified,
            mfa_enabled: user.mfa_enabled,
            locale: user.locale.clone(),
            status: user.status.as_str().to_string(),
            created_at: user.created_at.timestamp(),
            updated_at: user.updated_at.timestamp(),
        }
    }
}

