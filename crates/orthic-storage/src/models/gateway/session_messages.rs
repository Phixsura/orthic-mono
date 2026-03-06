//! SessionMessage entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// A single message within a managed conversation session.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SessionMessage {
    pub id: i64,
    pub session_id: String,
    pub turn_index: i32,
    pub role: String,
    pub sequence: i32,
    pub content: serde_json::Value,
    pub name: Option<String>,
    pub token_count: Option<i32>,
    pub created_at: DateTime<Utc>,
}

/// Changeset for creating a session message.
#[derive(Debug, Clone, Default)]
pub struct SessionMessageChangeset {
    pub session_id: Option<String>,
    pub turn_index: Option<i32>,
    pub role: Option<String>,
    pub sequence: Option<i32>,
    pub content: Option<serde_json::Value>,
    pub name: Option<Option<String>>,
    pub token_count: Option<Option<i32>>,
}

impl SessionMessageChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn session_id(mut self, v: impl Into<String>) -> Self {
        self.session_id = Some(v.into());
        self
    }

    pub fn turn_index(mut self, v: i32) -> Self {
        self.turn_index = Some(v);
        self
    }

    pub fn role(mut self, v: impl Into<String>) -> Self {
        self.role = Some(v.into());
        self
    }

    pub fn sequence(mut self, v: i32) -> Self {
        self.sequence = Some(v);
        self
    }

    pub fn content(mut self, v: serde_json::Value) -> Self {
        self.content = Some(v);
        self
    }

    pub fn name(mut self, v: Option<String>) -> Self {
        self.name = Some(v);
        self
    }

    pub fn token_count(mut self, v: Option<i32>) -> Self {
        self.token_count = Some(v);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_changeset_builder() {
        let cs = SessionMessageChangeset::new()
            .session_id("sess_test123")
            .turn_index(0)
            .role("user")
            .content(serde_json::json!([{"type": "text", "text": "hello"}]))
            .name(Some("Alice".to_string()))
            .token_count(Some(5));

        assert_eq!(cs.session_id, Some("sess_test123".to_string()));
        assert_eq!(cs.turn_index, Some(0));
        assert_eq!(cs.role, Some("user".to_string()));
        assert!(cs.content.is_some());
        assert_eq!(cs.name, Some(Some("Alice".to_string())));
        assert_eq!(cs.token_count, Some(Some(5)));
    }

    #[test]
    fn test_changeset_defaults() {
        let cs = SessionMessageChangeset::new();
        assert!(cs.session_id.is_none());
        assert!(cs.turn_index.is_none());
        assert!(cs.role.is_none());
        assert!(cs.content.is_none());
    }
}
