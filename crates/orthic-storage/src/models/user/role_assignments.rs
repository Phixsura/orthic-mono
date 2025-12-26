//! RoleAssignment entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// RoleAssignment entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RoleAssignment {
    pub id: String,
    pub user_id: String,
    pub role_id: String,
    pub scope_type: String,
    pub scope_id: Option<String>,
    pub assigned_by: Option<String>,
    pub valid_from: DateTime<Utc>,
    pub valid_until: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

/// RoleAssignment changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoleAssignmentChangeset {
    pub user_id: Option<String>,
    pub role_id: Option<String>,
    pub scope_type: Option<String>,
    pub scope_id: Option<Option<String>>,
    pub assigned_by: Option<Option<String>>,
    pub valid_from: Option<DateTime<Utc>>,
    pub valid_until: Option<Option<DateTime<Utc>>>,
    pub is_active: Option<bool>,
}

impl RoleAssignmentChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn role_id(mut self, v: impl Into<String>) -> Self {
        self.role_id = Some(v.into());
        self
    }

    pub fn scope_type(mut self, v: impl Into<String>) -> Self {
        self.scope_type = Some(v.into());
        self
    }

    pub fn scope_id(mut self, v: Option<String>) -> Self {
        self.scope_id = Some(v);
        self
    }

    pub fn assigned_by(mut self, v: Option<String>) -> Self {
        self.assigned_by = Some(v);
        self
    }

    pub fn valid_from(mut self, v: DateTime<Utc>) -> Self {
        self.valid_from = Some(v);
        self
    }

    pub fn valid_until(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.valid_until = Some(v);
        self
    }

    pub fn is_active(mut self, v: bool) -> Self {
        self.is_active = Some(v);
        self
    }

}

