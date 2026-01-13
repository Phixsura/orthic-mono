//! Webhook management DTOs.
//!
//! Request and response types for webhook API endpoints.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::service::{
    DeliveryInfo, PaginatedDeliveries, PaginatedWebhooks, TestWebhookResult, WebhookInfo,
};

// ============================================================================
// Webhook DTOs
// ============================================================================

/// Webhook response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct WebhookResponse {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub url: String,
    /// Secret is only returned on create
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<serde_json::Value>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_failure_at: Option<DateTime<Utc>>,
    pub failure_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<WebhookInfo> for WebhookResponse {
    fn from(w: WebhookInfo) -> Self {
        Self {
            id: w.id,
            workspace_id: w.workspace_id,
            name: w.name,
            url: w.url,
            secret: None, // Don't expose secret in normal responses
            events: w.events,
            enabled: w.enabled,
            retry_count: w.retry_count,
            timeout_seconds: w.timeout_seconds,
            headers: w.headers,
            last_triggered_at: w.last_triggered_at,
            last_success_at: w.last_success_at,
            last_failure_at: w.last_failure_at,
            failure_count: w.failure_count,
            created_at: w.created_at,
            updated_at: w.updated_at,
        }
    }
}

/// Webhook response with secret (only for create).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct WebhookWithSecretResponse {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub url: String,
    /// Secret is returned on create
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<WebhookInfo> for WebhookWithSecretResponse {
    fn from(w: WebhookInfo) -> Self {
        Self {
            id: w.id,
            workspace_id: w.workspace_id,
            name: w.name,
            url: w.url,
            secret: w.secret,
            events: w.events,
            enabled: w.enabled,
            retry_count: w.retry_count,
            timeout_seconds: w.timeout_seconds,
            headers: w.headers,
            created_at: w.created_at,
            updated_at: w.updated_at,
        }
    }
}

/// Paginated webhook list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct WebhookListResponse {
    pub items: Vec<WebhookResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

impl From<PaginatedWebhooks> for WebhookListResponse {
    fn from(p: PaginatedWebhooks) -> Self {
        Self {
            items: p.items.into_iter().map(WebhookResponse::from).collect(),
            total: p.total,
            page: p.page,
            per_page: p.per_page,
            total_pages: p.total_pages,
        }
    }
}

/// Query parameters for listing webhooks.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListWebhooksParams {
    pub enabled: Option<bool>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

/// Create webhook request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateWebhookRequest {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub secret: Option<String>,
    pub events: Vec<String>,
    #[serde(default)]
    pub retry_count: Option<i32>,
    #[serde(default)]
    pub timeout_seconds: Option<i32>,
    #[serde(default)]
    pub headers: Option<serde_json::Value>,
}

/// Update webhook request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateWebhookRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
    #[serde(default)]
    pub events: Option<Vec<String>>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub retry_count: Option<i32>,
    #[serde(default)]
    pub timeout_seconds: Option<i32>,
    #[serde(default)]
    pub headers: Option<serde_json::Value>,
}

// ============================================================================
// Delivery DTOs
// ============================================================================

/// Delivery response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DeliveryResponse {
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

impl From<DeliveryInfo> for DeliveryResponse {
    fn from(d: DeliveryInfo) -> Self {
        Self {
            id: d.id,
            webhook_id: d.webhook_id,
            event_type: d.event_type,
            payload: d.payload,
            attempt: d.attempt,
            status_code: d.status_code,
            response_body: d.response_body,
            response_time_ms: d.response_time_ms,
            status: d.status,
            error_message: d.error_message,
            created_at: d.created_at,
            delivered_at: d.delivered_at,
        }
    }
}

/// Paginated delivery list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DeliveryListResponse {
    pub items: Vec<DeliveryResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

impl From<PaginatedDeliveries> for DeliveryListResponse {
    fn from(p: PaginatedDeliveries) -> Self {
        Self {
            items: p.items.into_iter().map(DeliveryResponse::from).collect(),
            total: p.total,
            page: p.page,
            per_page: p.per_page,
            total_pages: p.total_pages,
        }
    }
}

/// Query parameters for listing deliveries.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListDeliveriesParams {
    pub status: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

// ============================================================================
// Test DTOs
// ============================================================================

/// Test webhook response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct TestWebhookResponse {
    pub success: bool,
    pub status_code: Option<i32>,
    pub response_time_ms: i32,
    pub response_body: Option<String>,
    pub error_message: Option<String>,
}

impl From<TestWebhookResult> for TestWebhookResponse {
    fn from(r: TestWebhookResult) -> Self {
        Self {
            success: r.success,
            status_code: r.status_code,
            response_time_ms: r.response_time_ms,
            response_body: r.response_body,
            error_message: r.error_message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_webhook_request_deserialize() {
        let json = r#"{
            "name": "My Webhook",
            "url": "https://example.com/webhook",
            "events": ["usage.recorded"]
        }"#;
        let req: CreateWebhookRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.name, "My Webhook");
        assert_eq!(req.url, "https://example.com/webhook");
        assert_eq!(req.events, vec!["usage.recorded"]);
        assert!(req.secret.is_none());
        assert!(req.retry_count.is_none());
    }

    #[test]
    fn test_update_webhook_request_deserialize() {
        let json = r#"{"enabled": false}"#;
        let req: UpdateWebhookRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.enabled, Some(false));
        assert!(req.name.is_none());
    }

    #[test]
    fn test_list_deliveries_params_deserialize() {
        let json = r#"{"status": "success", "page": 1}"#;
        let params: ListDeliveriesParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.status, Some("success".to_string()));
        assert_eq!(params.page, Some(1));
    }
}
