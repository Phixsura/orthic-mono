//! Webhook management service.
//!
//! Provides business logic for webhook operations:
//! - Webhook CRUD
//! - Webhook testing
//! - Delivery history

use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use orthic_storage::{Store, Webhook, WebhookChangeset, WebhookDelivery, WebhookStore};
use sha2::Sha256;

use crate::error::{ConsoleError, ConsoleResult};

/// Webhook information for API responses.
#[derive(Debug, Clone)]
pub struct WebhookInfo {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub creator_id: String,
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    pub headers: Option<serde_json::Value>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_failure_at: Option<DateTime<Utc>>,
    pub failure_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Webhook> for WebhookInfo {
    fn from(w: Webhook) -> Self {
        Self {
            id: w.id,
            workspace_id: w.workspace_id,
            organization_id: w.organization_id,
            creator_id: w.creator_id,
            name: w.name,
            url: w.url,
            secret: w.secret,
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

/// Webhook delivery information.
#[derive(Debug, Clone)]
pub struct DeliveryInfo {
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

impl From<WebhookDelivery> for DeliveryInfo {
    fn from(d: WebhookDelivery) -> Self {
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

/// Paginated webhook list.
#[derive(Debug, Clone)]
pub struct PaginatedWebhooks {
    pub items: Vec<WebhookInfo>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

/// Paginated delivery list.
#[derive(Debug, Clone)]
pub struct PaginatedDeliveries {
    pub items: Vec<DeliveryInfo>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

/// Query parameters for webhooks.
#[derive(Debug, Clone, Default)]
pub struct ListWebhooksQuery {
    pub enabled: Option<bool>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

/// Query parameters for deliveries.
#[derive(Debug, Clone, Default)]
pub struct ListDeliveriesQuery {
    pub status: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

/// Parameters for creating a webhook.
#[derive(Debug, Clone)]
pub struct CreateWebhookParams {
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub retry_count: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub headers: Option<serde_json::Value>,
}

/// Parameters for updating a webhook.
#[derive(Debug, Clone, Default)]
pub struct UpdateWebhookParams {
    pub name: Option<String>,
    pub url: Option<String>,
    pub secret: Option<String>,
    pub events: Option<Vec<String>>,
    pub enabled: Option<bool>,
    pub retry_count: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub headers: Option<serde_json::Value>,
}

/// Test webhook result.
#[derive(Debug, Clone)]
pub struct TestWebhookResult {
    pub success: bool,
    pub status_code: Option<i32>,
    pub response_time_ms: i32,
    pub response_body: Option<String>,
    pub error_message: Option<String>,
}

/// Webhook management service.
#[derive(Clone)]
pub struct WebhookService {
    webhook_store: WebhookStore,
}

impl WebhookService {
    /// Create a new Webhook service.
    pub fn new(store: Store) -> Self {
        let webhook_store = WebhookStore::new(store.pool().clone());
        Self { webhook_store }
    }

    /// List webhooks for a workspace.
    pub async fn list_webhooks(
        &self,
        workspace_id: &str,
        query: ListWebhooksQuery,
    ) -> ConsoleResult<PaginatedWebhooks> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);

        let all_webhooks = self
            .webhook_store
            .list_webhooks(workspace_id)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        // Apply filters
        let filtered: Vec<WebhookInfo> = all_webhooks
            .into_iter()
            .filter(|w| {
                if let Some(enabled) = query.enabled {
                    if w.enabled != enabled {
                        return false;
                    }
                }
                true
            })
            .map(WebhookInfo::from)
            .collect();

        let total = filtered.len();
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<WebhookInfo> = filtered
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedWebhooks {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get a webhook by ID.
    pub async fn get_webhook(
        &self,
        workspace_id: &str,
        webhook_id: &str,
    ) -> ConsoleResult<WebhookInfo> {
        let webhook = self
            .webhook_store
            .get_webhook(webhook_id)
            .await
            .map_err(|e| match e {
                orthic_storage::StorageError::NotFound(_) => {
                    ConsoleError::not_found(&format!("Webhook not found: {}", webhook_id))
                }
                _ => ConsoleError::database_error(e.to_string()),
            })?;

        // Verify workspace membership
        if webhook.workspace_id != workspace_id {
            return Err(ConsoleError::not_found(&format!(
                "Webhook not found: {}",
                webhook_id
            )));
        }

        Ok(WebhookInfo::from(webhook))
    }

    /// Create a new webhook.
    pub async fn create_webhook(
        &self,
        workspace_id: &str,
        organization_id: &str,
        creator_id: &str,
        params: CreateWebhookParams,
    ) -> ConsoleResult<WebhookInfo> {
        // Validate URL
        if !params.url.starts_with("https://") && !params.url.starts_with("http://") {
            return Err(ConsoleError::validation_error(
                "Webhook URL must start with http:// or https://",
            ));
        }

        // Validate events
        if params.events.is_empty() {
            return Err(ConsoleError::validation_error(
                "At least one event must be specified",
            ));
        }

        // Generate secret if not provided
        let secret = params.secret.or_else(|| Some(generate_secret()));

        let changeset = WebhookChangeset::new()
            .workspace_id(workspace_id)
            .organization_id(organization_id)
            .creator_id(creator_id)
            .name(&params.name)
            .url(&params.url)
            .secret(secret)
            .events(params.events)
            .retry_count(params.retry_count.unwrap_or(3))
            .timeout_seconds(params.timeout_seconds.unwrap_or(30))
            .headers(params.headers);

        let webhook = self
            .webhook_store
            .create_webhook(changeset)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(WebhookInfo::from(webhook))
    }

    /// Update a webhook.
    pub async fn update_webhook(
        &self,
        workspace_id: &str,
        webhook_id: &str,
        params: UpdateWebhookParams,
    ) -> ConsoleResult<WebhookInfo> {
        // Verify workspace membership first
        let existing = self.get_webhook(workspace_id, webhook_id).await?;

        // Validate URL if provided
        if let Some(ref url) = params.url {
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return Err(ConsoleError::validation_error(
                    "Webhook URL must start with http:// or https://",
                ));
            }
        }

        // Validate events if provided
        if let Some(ref events) = params.events {
            if events.is_empty() {
                return Err(ConsoleError::validation_error(
                    "At least one event must be specified",
                ));
            }
        }

        let webhook = self
            .webhook_store
            .update_webhook(
                &existing.id,
                params.name.as_deref(),
                params.url.as_deref(),
                params.secret.as_deref(),
                params.events,
                params.enabled,
                params.retry_count,
                params.timeout_seconds,
                params.headers,
            )
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(WebhookInfo::from(webhook))
    }

    /// Delete a webhook.
    pub async fn delete_webhook(&self, workspace_id: &str, webhook_id: &str) -> ConsoleResult<()> {
        // Verify workspace membership first
        self.get_webhook(workspace_id, webhook_id).await?;

        self.webhook_store
            .delete_webhook(webhook_id)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        Ok(())
    }

    /// Test a webhook by sending a test event.
    pub async fn test_webhook(
        &self,
        workspace_id: &str,
        webhook_id: &str,
    ) -> ConsoleResult<TestWebhookResult> {
        let webhook = self.get_webhook(workspace_id, webhook_id).await?;

        // Create test payload
        let payload = serde_json::json!({
            "event": "webhook.test",
            "timestamp": Utc::now().to_rfc3339(),
            "webhook_id": webhook_id,
            "message": "This is a test event from orthic-console"
        });

        // Send test request
        let start = std::time::Instant::now();
        let result = send_webhook_request(
            &webhook.url,
            &payload,
            webhook.secret.as_deref(),
            webhook.timeout_seconds,
        )
        .await;
        let response_time_ms = start.elapsed().as_millis() as i32;

        match result {
            Ok((status_code, response_body)) => {
                let success = (200..300).contains(&status_code);
                Ok(TestWebhookResult {
                    success,
                    status_code: Some(status_code),
                    response_time_ms,
                    response_body: Some(response_body),
                    error_message: if success {
                        None
                    } else {
                        Some(format!("HTTP {}", status_code))
                    },
                })
            }
            Err(e) => Ok(TestWebhookResult {
                success: false,
                status_code: None,
                response_time_ms,
                response_body: None,
                error_message: Some(e),
            }),
        }
    }

    /// List deliveries for a webhook.
    pub async fn list_deliveries(
        &self,
        workspace_id: &str,
        webhook_id: &str,
        query: ListDeliveriesQuery,
    ) -> ConsoleResult<PaginatedDeliveries> {
        // Verify workspace membership
        self.get_webhook(workspace_id, webhook_id).await?;

        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);

        let all_deliveries = self
            .webhook_store
            .list_deliveries(webhook_id, Some(1000))
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        // Apply filters
        let filtered: Vec<DeliveryInfo> = all_deliveries
            .into_iter()
            .filter(|d| {
                if let Some(ref status) = query.status {
                    if &d.status != status {
                        return false;
                    }
                }
                true
            })
            .map(DeliveryInfo::from)
            .collect();

        let total = filtered.len();
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<DeliveryInfo> = filtered
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedDeliveries {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get a delivery by ID.
    pub async fn get_delivery(
        &self,
        workspace_id: &str,
        webhook_id: &str,
        delivery_id: i64,
    ) -> ConsoleResult<DeliveryInfo> {
        // Verify workspace membership
        self.get_webhook(workspace_id, webhook_id).await?;

        let delivery = self
            .webhook_store
            .get_delivery(delivery_id)
            .await
            .map_err(|e| match e {
                orthic_storage::StorageError::NotFound(_) => {
                    ConsoleError::not_found(&format!("Delivery not found: {}", delivery_id))
                }
                _ => ConsoleError::database_error(e.to_string()),
            })?;

        // Verify delivery belongs to this webhook
        if delivery.webhook_id != webhook_id {
            return Err(ConsoleError::not_found(&format!(
                "Delivery not found: {}",
                delivery_id
            )));
        }

        Ok(DeliveryInfo::from(delivery))
    }
}

/// Generate a random webhook secret.
fn generate_secret() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let bytes: Vec<u8> = (0..32).map(|_| rng.gen()).collect();
    format!("whsec_{}", hex::encode(bytes))
}

/// Generate HMAC-SHA256 signature for webhook payload.
#[allow(dead_code)]
fn generate_signature(payload: &[u8], secret: &str) -> String {
    type HmacSha256 = Hmac<Sha256>;
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
    mac.update(payload);
    let result = mac.finalize();
    format!("sha256={}", hex::encode(result.into_bytes()))
}

/// Send a webhook request.
async fn send_webhook_request(
    url: &str,
    payload: &serde_json::Value,
    secret: Option<&str>,
    timeout_seconds: i32,
) -> Result<(i32, String), String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_seconds as u64))
        .build()
        .map_err(|e| e.to_string())?;

    let payload_bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;

    let mut request = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("User-Agent", "orthic-console/1.0");

    // Add signature header if secret is provided
    if let Some(secret) = secret {
        let signature = generate_signature(&payload_bytes, secret);
        request = request.header("X-Webhook-Signature", signature);
    }

    let response = request
        .body(payload_bytes)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let status = response.status().as_u16() as i32;
    let body = response.text().await.unwrap_or_default();

    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_webhooks_query_defaults() {
        let query = ListWebhooksQuery::default();
        assert!(query.enabled.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_update_webhook_params_defaults() {
        let params = UpdateWebhookParams::default();
        assert!(params.name.is_none());
        assert!(params.url.is_none());
        assert!(params.secret.is_none());
        assert!(params.events.is_none());
        assert!(params.enabled.is_none());
    }

    #[test]
    fn test_generate_secret() {
        let secret = generate_secret();
        assert!(secret.starts_with("whsec_"));
        assert_eq!(secret.len(), 70); // "whsec_" + 64 hex chars
    }

    #[test]
    fn test_generate_signature() {
        let payload = b"test payload";
        let secret = "test_secret";
        let sig = generate_signature(payload, secret);
        assert!(sig.starts_with("sha256="));
    }
}
