//! LmSession entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// LmSession entity — server-side conversation session.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct LmSession {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub api_key_id: Option<String>,
    pub model: Option<String>,
    pub status: String,
    pub max_turns: Option<i32>,
    pub current_turn: i32,
    pub last_response_id: Option<String>,
    pub system_prompt: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub expires_at: Option<DateTime<Utc>>,
    pub managed_context: bool,
    pub max_context_tokens: Option<i32>,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cost_microcents: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// LmSession changeset for create/update.
#[derive(Debug, Clone, Default)]
pub struct LmSessionChangeset {
    pub id: Option<String>,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub api_key_id: Option<Option<String>>,
    pub model: Option<Option<String>>,
    pub status: Option<String>,
    pub max_turns: Option<Option<i32>>,
    pub current_turn: Option<i32>,
    pub last_response_id: Option<Option<String>>,
    pub system_prompt: Option<Option<String>>,
    pub metadata: Option<Option<serde_json::Value>>,
    pub expires_at: Option<Option<DateTime<Utc>>>,
    pub managed_context: Option<bool>,
    pub max_context_tokens: Option<Option<i32>>,
}

impl LmSessionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn id(mut self, v: impl Into<String>) -> Self {
        self.id = Some(v.into());
        self
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn api_key_id(mut self, v: Option<String>) -> Self {
        self.api_key_id = Some(v);
        self
    }

    pub fn model(mut self, v: Option<String>) -> Self {
        self.model = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn max_turns(mut self, v: Option<i32>) -> Self {
        self.max_turns = Some(v);
        self
    }

    pub fn current_turn(mut self, v: i32) -> Self {
        self.current_turn = Some(v);
        self
    }

    pub fn last_response_id(mut self, v: Option<String>) -> Self {
        self.last_response_id = Some(v);
        self
    }

    pub fn system_prompt(mut self, v: Option<String>) -> Self {
        self.system_prompt = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    pub fn expires_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn managed_context(mut self, v: bool) -> Self {
        self.managed_context = Some(v);
        self
    }

    pub fn max_context_tokens(mut self, v: Option<i32>) -> Self {
        self.max_context_tokens = Some(v);
        self
    }
}
