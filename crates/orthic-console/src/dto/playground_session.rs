//! Playground session DTOs.

use chrono::{DateTime, Utc};
use orthic_storage::{PlaygroundSession, PlaygroundSessionSummary};
use serde::{Deserialize, Serialize};

// ============================================================
// Request DTOs
// ============================================================

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreatePlaygroundSessionRequest {
    pub name: String,
    #[serde(default)]
    pub route_name: Option<String>,
    #[serde(default)]
    pub settings: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdatePlaygroundSessionRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub route_name: Option<String>,
    #[serde(default)]
    pub messages: Option<serde_json::Value>,
    #[serde(default)]
    pub settings: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListPlaygroundSessionsParams {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

// ============================================================
// Response DTOs
// ============================================================

/// Full session response (includes messages).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlaygroundSessionResponse {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub route_name: Option<String>,
    pub messages: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<PlaygroundSession> for PlaygroundSessionResponse {
    fn from(s: PlaygroundSession) -> Self {
        Self {
            id: s.id,
            workspace_id: s.workspace_id,
            name: s.name,
            route_name: s.route_name,
            messages: s.messages,
            settings: s.settings,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}

/// Summary response for list (no messages, has count).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlaygroundSessionSummaryResponse {
    pub id: String,
    pub name: String,
    pub route_name: Option<String>,
    pub message_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<PlaygroundSessionSummary> for PlaygroundSessionSummaryResponse {
    fn from(s: PlaygroundSessionSummary) -> Self {
        Self {
            id: s.id,
            name: s.name,
            route_name: s.route_name,
            message_count: s.message_count,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}

/// Paginated list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlaygroundSessionListResponse {
    pub data: Vec<PlaygroundSessionSummaryResponse>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}
