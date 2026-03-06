//! Session DTOs for API layer.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Request to create a new session.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateSessionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
    /// Session TTL in seconds. If not set, session does not expire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in_seconds: Option<i64>,
    /// Enable server-side conversation history management.
    #[serde(default)]
    pub managed_context: Option<bool>,
    /// Max tokens for sliding-window context truncation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_context_tokens: Option<i32>,
}

impl CreateSessionRequest {
    /// Cap fields to sane upper bounds.
    ///
    /// Only enforces upper limits — lower-bound validation (rejecting ≤0)
    /// is handled by the service layer with proper error messages.
    pub fn validate(&mut self) {
        if let Some(ref mut mt) = self.max_turns {
            *mt = (*mt).min(10_000);
        }
        if let Some(ref mut mct) = self.max_context_tokens {
            *mct = (*mct).min(2_000_000);
        }
        if let Some(ref mut exp) = self.expires_in_seconds {
            // Cap at 30 days
            *exp = (*exp).min(30 * 24 * 3600);
        }
    }
}

/// Query parameters for listing sessions.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListSessionsParams {
    pub status: Option<String>,
    pub model: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Session response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct SessionResponse {
    pub id: String,
    pub workspace_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub status: String,
    pub current_turn: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_response_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    pub managed_context: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_context_tokens: Option<i32>,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cost_microcents: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<orthic_storage::LmSession> for SessionResponse {
    fn from(s: orthic_storage::LmSession) -> Self {
        Self {
            id: s.id,
            workspace_id: s.workspace_id,
            model: s.model,
            status: s.status,
            current_turn: s.current_turn,
            max_turns: s.max_turns,
            last_response_id: s.last_response_id,
            system_prompt: s.system_prompt,
            metadata: s.metadata,
            expires_at: s.expires_at,
            managed_context: s.managed_context,
            max_context_tokens: s.max_context_tokens,
            total_input_tokens: s.total_input_tokens,
            total_output_tokens: s.total_output_tokens,
            total_cost_microcents: s.total_cost_microcents,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}

/// Paginated sessions response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct SessionListResponse {
    pub data: Vec<SessionResponse>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// A single managed-context message.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct SessionMessageResponse {
    pub turn_index: i32,
    pub role: String,
    pub content: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_count: Option<i32>,
    pub created_at: DateTime<Utc>,
}

impl From<orthic_storage::SessionMessage> for SessionMessageResponse {
    fn from(m: orthic_storage::SessionMessage) -> Self {
        Self {
            turn_index: m.turn_index,
            role: m.role,
            content: m.content,
            name: m.name,
            token_count: m.token_count,
            created_at: m.created_at,
        }
    }
}
