//! RequestFeedback entity, changeset, and history for audit trail.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::str::FromStr;

/// Actor type for audit trail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    User,
    ApiKey,
    System,
}

impl ActorType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActorType::User => "user",
            ActorType::ApiKey => "api_key",
            ActorType::System => "system",
        }
    }
}

impl std::fmt::Display for ActorType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for ActorType {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "user" => ActorType::User,
            "api_key" => ActorType::ApiKey,
            _ => ActorType::System,
        })
    }
}

/// RequestFeedback entity - user feedback on LLM responses.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RequestFeedback {
    pub id: i64,
    pub logid: String,

    // Ownership context
    pub workspace_id: String,
    pub organization_id: Option<String>,
    pub api_key_id: Option<String>,

    // Feedback content
    pub rating: i16, // 1 = positive, -1 = negative
    pub comment: Option<String>,
    pub tags: Option<Vec<String>>,

    // Context from original request
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,

    // Metadata
    pub feedback_source: Option<String>,
    pub user_id: Option<String>,
    pub end_user_id: Option<String>,

    // Audit fields
    pub version: i32,
    pub created_by_id: String,
    pub created_by_type: String,
    pub updated_by_id: Option<String>,
    pub updated_by_type: Option<String>,

    // Timestamps
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// RequestFeedback changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RequestFeedbackChangeset {
    pub logid: Option<String>,
    pub workspace_id: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub api_key_id: Option<Option<String>>,
    pub rating: Option<i16>,
    pub comment: Option<Option<String>>,
    pub tags: Option<Option<Vec<String>>>,
    pub model: Option<Option<String>>,
    pub route_id: Option<Option<String>>,
    pub provider_id: Option<Option<String>>,
    pub feedback_source: Option<Option<String>>,
    pub user_id: Option<Option<String>>,
    pub end_user_id: Option<Option<String>>,
    // Audit fields
    pub created_by_id: Option<String>,
    pub created_by_type: Option<String>,
}

impl RequestFeedbackChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn logid(mut self, v: impl Into<String>) -> Self {
        self.logid = Some(v.into());
        self
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn api_key_id(mut self, v: Option<String>) -> Self {
        self.api_key_id = Some(v);
        self
    }

    pub fn rating(mut self, v: i16) -> Self {
        self.rating = Some(v);
        self
    }

    pub fn comment(mut self, v: Option<String>) -> Self {
        self.comment = Some(v);
        self
    }

    pub fn tags(mut self, v: Option<Vec<String>>) -> Self {
        self.tags = Some(v);
        self
    }

    pub fn model(mut self, v: Option<String>) -> Self {
        self.model = Some(v);
        self
    }

    pub fn route_id(mut self, v: Option<String>) -> Self {
        self.route_id = Some(v);
        self
    }

    pub fn provider_id(mut self, v: Option<String>) -> Self {
        self.provider_id = Some(v);
        self
    }

    pub fn feedback_source(mut self, v: Option<String>) -> Self {
        self.feedback_source = Some(v);
        self
    }

    pub fn user_id(mut self, v: Option<String>) -> Self {
        self.user_id = Some(v);
        self
    }

    pub fn end_user_id(mut self, v: Option<String>) -> Self {
        self.end_user_id = Some(v);
        self
    }

    pub fn created_by(mut self, id: impl Into<String>, actor_type: ActorType) -> Self {
        self.created_by_id = Some(id.into());
        self.created_by_type = Some(actor_type.as_str().to_string());
        self
    }
}

impl RequestFeedback {
    /// Check if feedback is positive.
    pub fn is_positive(&self) -> bool {
        self.rating > 0
    }

    /// Check if feedback is negative.
    pub fn is_negative(&self) -> bool {
        self.rating < 0
    }
}

/// RequestFeedbackHistory - audit trail for feedback changes.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RequestFeedbackHistory {
    pub id: i64,
    pub feedback_id: i64,

    // Snapshot of feedback at this version
    pub logid: String,
    pub workspace_id: String,
    pub organization_id: Option<String>,
    pub api_key_id: Option<String>,
    pub rating: i16,
    pub comment: Option<String>,
    pub tags: Option<Vec<String>>,
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub feedback_source: Option<String>,
    pub user_id: Option<String>,
    pub end_user_id: Option<String>,

    // Version info
    pub version: i32,

    // Change metadata
    pub operation: String, // update, delete
    pub changed_by_id: String,
    pub changed_by_type: String,
    pub changed_at: DateTime<Utc>,
    pub change_reason: Option<String>,
    pub changed_fields: Option<Vec<String>>,
}

/// Changeset for creating feedback history entry.
#[derive(Debug, Clone, Default)]
pub struct RequestFeedbackHistoryChangeset {
    pub feedback_id: i64,
    pub logid: String,
    pub workspace_id: String,
    pub organization_id: Option<String>,
    pub api_key_id: Option<String>,
    pub rating: i16,
    pub comment: Option<String>,
    pub tags: Option<Vec<String>>,
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub feedback_source: Option<String>,
    pub user_id: Option<String>,
    pub end_user_id: Option<String>,
    pub version: i32,
    pub operation: String,
    pub changed_by_id: String,
    pub changed_by_type: String,
    pub change_reason: Option<String>,
    pub changed_fields: Option<Vec<String>>,
}

impl RequestFeedbackHistoryChangeset {
    /// Create history entry from existing feedback before update/delete.
    pub fn from_feedback(
        feedback: &RequestFeedback,
        operation: &str,
        changed_by_id: &str,
        changed_by_type: ActorType,
    ) -> Self {
        Self {
            feedback_id: feedback.id,
            logid: feedback.logid.clone(),
            workspace_id: feedback.workspace_id.clone(),
            organization_id: feedback.organization_id.clone(),
            api_key_id: feedback.api_key_id.clone(),
            rating: feedback.rating,
            comment: feedback.comment.clone(),
            tags: feedback.tags.clone(),
            model: feedback.model.clone(),
            route_id: feedback.route_id.clone(),
            provider_id: feedback.provider_id.clone(),
            feedback_source: feedback.feedback_source.clone(),
            user_id: feedback.user_id.clone(),
            end_user_id: feedback.end_user_id.clone(),
            version: feedback.version,
            operation: operation.to_string(),
            changed_by_id: changed_by_id.to_string(),
            changed_by_type: changed_by_type.as_str().to_string(),
            change_reason: None,
            changed_fields: None,
        }
    }

    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.change_reason = Some(reason.into());
        self
    }

    pub fn with_changed_fields(mut self, fields: Vec<String>) -> Self {
        self.changed_fields = Some(fields);
        self
    }
}
