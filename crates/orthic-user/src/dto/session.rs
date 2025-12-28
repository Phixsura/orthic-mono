//! Session DTOs.

use serde::{Deserialize, Serialize};

use crate::types::Session;

// ============================================================
// List Sessions
// ============================================================

/// List sessions request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListSessionsDto {
    /// User ID.
    pub user_id: String,

    /// Current session ID (to mark as current).
    pub current_session_id: Option<String>,
}

/// Session info DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfoDto {
    pub id: String,
    pub auth_method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    pub is_current: bool,
    pub created_at: i64,
    pub last_active_at: i64,
    pub expires_at: i64,
}

impl SessionInfoDto {
    /// Create from Session with current session marking.
    pub fn from_session(session: Session, current_session_id: &str) -> Self {
        Self {
            id: session.id.clone(),
            auth_method: session.auth_method.as_str().to_string(),
            ip_address: session.ip_address.map(|ip| ip.to_string()),
            user_agent: session.user_agent,
            is_current: session.id == current_session_id,
            created_at: session.created_at.timestamp(),
            last_active_at: session.last_active_at.timestamp(),
            expires_at: session.expires_at.timestamp(),
        }
    }
}

/// List sessions response DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListSessionsResultDto {
    pub sessions: Vec<SessionInfoDto>,
}

// ============================================================
// Revoke Session
// ============================================================

/// Revoke session request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevokeSessionDto {
    /// User ID (for authorization check).
    pub user_id: String,

    /// Session ID to revoke.
    pub session_id: String,
}
