//! User entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// User entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub email_verified: bool,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub locale: String,
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub mfa_enabled: bool,
    pub mfa_secret: Option<String>,
    pub status: String,
    pub failed_login_count: i32,
    pub locked_until: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub last_login_ip: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// User changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserChangeset {
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub display_name: Option<Option<String>>,
    pub avatar_url: Option<Option<String>>,
    pub locale: Option<String>,
    pub phone: Option<Option<String>>,
    pub phone_verified: Option<bool>,
    pub mfa_enabled: Option<bool>,
    pub mfa_secret: Option<Option<String>>,
    pub status: Option<String>,
    pub failed_login_count: Option<i32>,
    pub locked_until: Option<Option<DateTime<Utc>>>,
    pub last_login_at: Option<Option<DateTime<Utc>>>,
    pub last_login_ip: Option<Option<String>>,
    pub deleted_at: Option<Option<DateTime<Utc>>>,
}

impl UserChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn email(mut self, v: impl Into<String>) -> Self {
        self.email = Some(v.into());
        self
    }

    pub fn email_verified(mut self, v: bool) -> Self {
        self.email_verified = Some(v);
        self
    }

    pub fn display_name(mut self, v: Option<String>) -> Self {
        self.display_name = Some(v);
        self
    }

    pub fn avatar_url(mut self, v: Option<String>) -> Self {
        self.avatar_url = Some(v);
        self
    }

    pub fn locale(mut self, v: impl Into<String>) -> Self {
        self.locale = Some(v.into());
        self
    }

    pub fn phone(mut self, v: Option<String>) -> Self {
        self.phone = Some(v);
        self
    }

    pub fn phone_verified(mut self, v: bool) -> Self {
        self.phone_verified = Some(v);
        self
    }

    pub fn mfa_enabled(mut self, v: bool) -> Self {
        self.mfa_enabled = Some(v);
        self
    }

    pub fn mfa_secret(mut self, v: Option<String>) -> Self {
        self.mfa_secret = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn failed_login_count(mut self, v: i32) -> Self {
        self.failed_login_count = Some(v);
        self
    }

    pub fn locked_until(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.locked_until = Some(v);
        self
    }

    pub fn last_login_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_login_at = Some(v);
        self
    }

    pub fn last_login_ip(mut self, v: Option<String>) -> Self {
        self.last_login_ip = Some(v);
        self
    }

    pub fn deleted_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.deleted_at = Some(v);
        self
    }

}

