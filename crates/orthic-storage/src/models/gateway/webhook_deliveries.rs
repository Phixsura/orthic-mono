//! WebhookDelivery entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// WebhookDelivery entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WebhookDelivery {
    pub id: i64,
    pub webhook_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub attempt: i32,
    pub status_code: Option<i32>,
    pub response_body: Option<String>,
    pub response_time_ms: Option<i32>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub delivered_at: Option<DateTime<Utc>>,
}

/// WebhookDelivery changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebhookDeliveryChangeset {
    pub webhook_id: Option<String>,
    pub event_type: Option<String>,
    pub payload: Option<serde_json::Value>,
    pub attempt: Option<i32>,
    pub status_code: Option<Option<i32>>,
    pub response_body: Option<Option<String>>,
    pub response_time_ms: Option<Option<i32>>,
    pub status: Option<String>,
    pub error_message: Option<Option<String>>,
    pub delivered_at: Option<Option<DateTime<Utc>>>,
}

impl WebhookDeliveryChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn webhook_id(mut self, v: impl Into<String>) -> Self {
        self.webhook_id = Some(v.into());
        self
    }

    pub fn event_type(mut self, v: impl Into<String>) -> Self {
        self.event_type = Some(v.into());
        self
    }

    pub fn payload(mut self, v: serde_json::Value) -> Self {
        self.payload = Some(v);
        self
    }

    pub fn attempt(mut self, v: i32) -> Self {
        self.attempt = Some(v);
        self
    }

    pub fn status_code(mut self, v: Option<i32>) -> Self {
        self.status_code = Some(v);
        self
    }

    pub fn response_body(mut self, v: Option<String>) -> Self {
        self.response_body = Some(v);
        self
    }

    pub fn response_time_ms(mut self, v: Option<i32>) -> Self {
        self.response_time_ms = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn error_message(mut self, v: Option<String>) -> Self {
        self.error_message = Some(v);
        self
    }

    pub fn delivered_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.delivered_at = Some(v);
        self
    }

}

