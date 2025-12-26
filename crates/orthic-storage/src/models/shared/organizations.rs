//! Organization entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Organization entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub owner_user_id: String,
    pub org_type: String,
    pub description: Option<String>,
    pub logo_url: Option<String>,
    pub website: Option<String>,
    pub settings: Option<serde_json::Value>,
    pub max_members: Option<i32>,
    pub max_endpoints: Option<i32>,
    pub max_api_keys: Option<i32>,
    pub allowed_email_domains: Option<Vec<String>>,
    pub security_policy: Option<serde_json::Value>,
    pub sso_required: bool,
    pub status: String,
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Organization changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrganizationChangeset {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub owner_user_id: Option<String>,
    pub org_type: Option<String>,
    pub description: Option<Option<String>>,
    pub logo_url: Option<Option<String>>,
    pub website: Option<Option<String>>,
    pub settings: Option<Option<serde_json::Value>>,
    pub max_members: Option<Option<i32>>,
    pub max_endpoints: Option<Option<i32>>,
    pub max_api_keys: Option<Option<i32>>,
    pub allowed_email_domains: Option<Option<Vec<String>>>,
    pub security_policy: Option<Option<serde_json::Value>>,
    pub sso_required: Option<bool>,
    pub status: Option<String>,
    pub deleted_at: Option<Option<DateTime<Utc>>>,
}

impl OrganizationChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn slug(mut self, v: impl Into<String>) -> Self {
        self.slug = Some(v.into());
        self
    }

    pub fn owner_user_id(mut self, v: impl Into<String>) -> Self {
        self.owner_user_id = Some(v.into());
        self
    }

    pub fn org_type(mut self, v: impl Into<String>) -> Self {
        self.org_type = Some(v.into());
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn logo_url(mut self, v: Option<String>) -> Self {
        self.logo_url = Some(v);
        self
    }

    pub fn website(mut self, v: Option<String>) -> Self {
        self.website = Some(v);
        self
    }

    pub fn settings(mut self, v: Option<serde_json::Value>) -> Self {
        self.settings = Some(v);
        self
    }

    pub fn max_members(mut self, v: Option<i32>) -> Self {
        self.max_members = Some(v);
        self
    }

    pub fn max_endpoints(mut self, v: Option<i32>) -> Self {
        self.max_endpoints = Some(v);
        self
    }

    pub fn max_api_keys(mut self, v: Option<i32>) -> Self {
        self.max_api_keys = Some(v);
        self
    }

    pub fn allowed_email_domains(mut self, v: Option<Vec<String>>) -> Self {
        self.allowed_email_domains = Some(v);
        self
    }

    pub fn security_policy(mut self, v: Option<serde_json::Value>) -> Self {
        self.security_policy = Some(v);
        self
    }

    pub fn sso_required(mut self, v: bool) -> Self {
        self.sso_required = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn deleted_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.deleted_at = Some(v);
        self
    }

}

