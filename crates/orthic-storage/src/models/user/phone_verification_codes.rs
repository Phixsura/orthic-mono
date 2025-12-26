//! PhoneVerificationCode entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// PhoneVerificationCode entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PhoneVerificationCode {
    pub id: String,
    pub phone: String,
    pub code_hash: String,
    pub purpose: String,
    pub attempts: i32,
    pub expires_at: DateTime<Utc>,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// PhoneVerificationCode changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhoneVerificationCodeChangeset {
    pub phone: Option<String>,
    pub code_hash: Option<String>,
    pub purpose: Option<String>,
    pub attempts: Option<i32>,
    pub expires_at: Option<DateTime<Utc>>,
    pub verified_at: Option<Option<DateTime<Utc>>>,
}

impl PhoneVerificationCodeChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn phone(mut self, v: impl Into<String>) -> Self {
        self.phone = Some(v.into());
        self
    }

    pub fn code_hash(mut self, v: impl Into<String>) -> Self {
        self.code_hash = Some(v.into());
        self
    }

    pub fn purpose(mut self, v: impl Into<String>) -> Self {
        self.purpose = Some(v.into());
        self
    }

    pub fn attempts(mut self, v: i32) -> Self {
        self.attempts = Some(v);
        self
    }

    pub fn expires_at(mut self, v: DateTime<Utc>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn verified_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.verified_at = Some(v);
        self
    }

}

