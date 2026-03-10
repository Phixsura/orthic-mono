//! Webhook storage operations.

use crate::id::{gen_id, IdPrefix};
use crate::models::{Webhook, WebhookChangeset, WebhookDelivery, WebhookDeliveryChangeset};
use crate::{DbPool, StorageError};
use chrono::{DateTime, Utc};

/// Storage operations for webhooks and deliveries.
#[derive(Clone)]
pub struct WebhookStore {
    pool: DbPool,
}

impl WebhookStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    // ========================================================
    // Webhook operations
    // ========================================================

    /// List webhooks for a workspace.
    pub async fn list_webhooks(&self, workspace_id: &str) -> Result<Vec<Webhook>, StorageError> {
        sqlx::query_as::<_, Webhook>(
            r#"
            SELECT id, workspace_id, organization_id, name, url, secret, events,
                   enabled, retry_count, timeout_seconds, headers,
                   last_triggered_at, last_success_at, last_failure_at,
                   failure_count, creator_id, created_at, updated_at
            FROM webhooks
            WHERE workspace_id = $1
            ORDER BY name
            LIMIT 500
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get a webhook by ID.
    pub async fn get_webhook(&self, id: &str) -> Result<Webhook, StorageError> {
        sqlx::query_as::<_, Webhook>(
            r#"
            SELECT id, workspace_id, organization_id, name, url, secret, events,
                   enabled, retry_count, timeout_seconds, headers,
                   last_triggered_at, last_success_at, last_failure_at,
                   failure_count, creator_id, created_at, updated_at
            FROM webhooks
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("webhook: {id}")))
    }

    /// Create a new webhook.
    pub async fn create_webhook(&self, w: WebhookChangeset) -> Result<Webhook, StorageError> {
        let id = gen_id(IdPrefix::Webhook);
        sqlx::query_as::<_, Webhook>(
            r#"
            INSERT INTO webhooks
                (id, workspace_id, organization_id, name, url, secret, events,
                 retry_count, timeout_seconds, headers, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7,
                    COALESCE($8, 3), COALESCE($9, 30), $10, $11)
            RETURNING id, workspace_id, organization_id, name, url, secret, events,
                      enabled, retry_count, timeout_seconds, headers,
                      last_triggered_at, last_success_at, last_failure_at,
                      failure_count, creator_id, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&w.workspace_id)
        .bind(&w.organization_id)
        .bind(&w.name)
        .bind(&w.url)
        .bind(&w.secret)
        .bind(&w.events)
        .bind(w.retry_count)
        .bind(w.timeout_seconds)
        .bind(&w.headers)
        .bind(&w.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a webhook.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_webhook(
        &self,
        id: &str,
        name: Option<&str>,
        url: Option<&str>,
        secret: Option<&str>,
        events: Option<Vec<String>>,
        enabled: Option<bool>,
        retry_count: Option<i32>,
        timeout_seconds: Option<i32>,
        headers: Option<serde_json::Value>,
    ) -> Result<Webhook, StorageError> {
        sqlx::query_as::<_, Webhook>(
            r#"
            UPDATE webhooks
            SET name = COALESCE($2, name),
                url = COALESCE($3, url),
                secret = COALESCE($4, secret),
                events = COALESCE($5, events),
                enabled = COALESCE($6, enabled),
                retry_count = COALESCE($7, retry_count),
                timeout_seconds = COALESCE($8, timeout_seconds),
                headers = COALESCE($9, headers),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, workspace_id, organization_id, name, url, secret, events,
                      enabled, retry_count, timeout_seconds, headers,
                      last_triggered_at, last_success_at, last_failure_at,
                      failure_count, creator_id, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(url)
        .bind(secret)
        .bind(events)
        .bind(enabled)
        .bind(retry_count)
        .bind(timeout_seconds)
        .bind(headers)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("webhook: {id}")))
    }

    /// Delete a webhook.
    pub async fn delete_webhook(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM webhooks WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("webhook: {id}")));
        }
        Ok(())
    }

    /// Find webhooks subscribed to an event.
    pub async fn find_by_event(&self, event: &str) -> Result<Vec<Webhook>, StorageError> {
        sqlx::query_as::<_, Webhook>(
            r#"
            SELECT id, workspace_id, organization_id, name, url, secret, events,
                   enabled, retry_count, timeout_seconds, headers,
                   last_triggered_at, last_success_at, last_failure_at,
                   failure_count, creator_id, created_at, updated_at
            FROM webhooks
            WHERE enabled = true AND $1 = ANY(events)
            "#,
        )
        .bind(event)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update webhook status after delivery.
    pub async fn update_status(&self, id: &str, success: bool) -> Result<(), StorageError> {
        if success {
            sqlx::query(
                r#"
                UPDATE webhooks
                SET last_triggered_at = NOW(),
                    last_success_at = NOW(),
                    failure_count = 0,
                    updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(id)
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query(
                r#"
                UPDATE webhooks
                SET last_triggered_at = NOW(),
                    last_failure_at = NOW(),
                    failure_count = failure_count + 1,
                    updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(id)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    // ========================================================
    // Webhook Delivery operations
    // ========================================================

    /// Create a new delivery record.
    pub async fn create_delivery(&self, d: WebhookDeliveryChangeset) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO webhook_deliveries
                (webhook_id, event_type, payload, status)
            VALUES ($1, $2, $3, 'pending')
            RETURNING id
            "#,
        )
        .bind(&d.webhook_id)
        .bind(&d.event_type)
        .bind(&d.payload)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// Update delivery result.
    pub async fn update_delivery(
        &self,
        id: i64,
        status_code: Option<i32>,
        response_body: Option<&str>,
        response_time_ms: Option<i32>,
        status: &str,
        error_message: Option<&str>,
    ) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            UPDATE webhook_deliveries
            SET status_code = $2,
                response_body = $3,
                response_time_ms = $4,
                status = $5,
                error_message = $6,
                delivered_at = CASE WHEN $5 = 'success' THEN NOW() ELSE delivered_at END
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(status_code)
        .bind(response_body)
        .bind(response_time_ms)
        .bind(status)
        .bind(error_message)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Increment delivery attempt.
    pub async fn increment_attempt(&self, id: i64) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            UPDATE webhook_deliveries
            SET attempt = attempt + 1,
                status = 'retrying'
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Get delivery by ID.
    pub async fn get_delivery(&self, id: i64) -> Result<WebhookDelivery, StorageError> {
        sqlx::query_as::<_, WebhookDelivery>(
            r#"
            SELECT id, webhook_id, event_type, payload, attempt,
                   status_code, response_body, response_time_ms,
                   status, error_message, created_at, delivered_at
            FROM webhook_deliveries
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("webhook_delivery: {id}")))
    }

    /// List deliveries for a webhook.
    pub async fn list_deliveries(
        &self,
        webhook_id: &str,
        limit: Option<i64>,
    ) -> Result<Vec<WebhookDelivery>, StorageError> {
        let limit = limit.unwrap_or(100).min(1000);
        sqlx::query_as::<_, WebhookDelivery>(
            r#"
            SELECT id, webhook_id, event_type, payload, attempt,
                   status_code, response_body, response_time_ms,
                   status, error_message, created_at, delivered_at
            FROM webhook_deliveries
            WHERE webhook_id = $1
            ORDER BY created_at DESC
            LIMIT $2
            "#,
        )
        .bind(webhook_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List deliveries with SQL-level filtering, pagination, and total count.
    pub async fn list_deliveries_filtered(
        &self,
        webhook_id: &str,
        status: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<WebhookDelivery>, i64), StorageError> {
        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM webhook_deliveries
            WHERE webhook_id = $1
              AND ($2::text IS NULL OR status = $2)
            "#,
        )
        .bind(webhook_id)
        .bind(status)
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query_as::<_, WebhookDelivery>(
            r#"
            SELECT id, webhook_id, event_type, payload, attempt,
                   status_code, response_body, response_time_ms,
                   status, error_message, created_at, delivered_at
            FROM webhook_deliveries
            WHERE webhook_id = $1
              AND ($2::text IS NULL OR status = $2)
            ORDER BY created_at DESC
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(webhook_id)
        .bind(status)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((rows, count))
    }

    /// Get pending/failed deliveries for retry.
    pub async fn get_pending_deliveries(
        &self,
        limit: i64,
    ) -> Result<Vec<WebhookDelivery>, StorageError> {
        sqlx::query_as::<_, WebhookDelivery>(
            r#"
            SELECT d.id, d.webhook_id, d.event_type, d.payload, d.attempt,
                   d.status_code, d.response_body, d.response_time_ms,
                   d.status, d.error_message, d.created_at, d.delivered_at
            FROM webhook_deliveries d
            INNER JOIN webhooks w ON d.webhook_id = w.id
            WHERE d.status IN ('pending', 'retrying')
              AND d.attempt < w.retry_count
              AND w.enabled = true
            ORDER BY d.created_at
            LIMIT $1
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Delete old deliveries (for retention policy).
    pub async fn delete_old_deliveries(&self, before: DateTime<Utc>) -> Result<u64, StorageError> {
        let result = sqlx::query("DELETE FROM webhook_deliveries WHERE created_at < $1")
            .bind(before)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }
}

/// Webhook event types.
pub struct WebhookEvent;

impl WebhookEvent {
    // Usage events
    pub const USAGE_RECORDED: &'static str = "usage.recorded";
    pub const USAGE_DAILY_SUMMARY: &'static str = "usage.daily_summary";

    // Quota events
    pub const QUOTA_WARNING: &'static str = "quota.warning";
    pub const QUOTA_EXCEEDED: &'static str = "quota.exceeded";

    // Credits events
    pub const CREDITS_LOW: &'static str = "credits.low";
    pub const CREDITS_DEPLETED: &'static str = "credits.depleted";
    pub const CREDITS_ADDED: &'static str = "credits.added";

    // API Key events
    pub const API_KEY_CREATED: &'static str = "api_key.created";
    pub const API_KEY_DELETED: &'static str = "api_key.deleted";
    pub const API_KEY_EXPIRED: &'static str = "api_key.expired";

    // Endpoint events
    pub const ENDPOINT_CREATED: &'static str = "endpoint.created";
    pub const ENDPOINT_DELETED: &'static str = "endpoint.deleted";
    pub const ENDPOINT_STATUS_CHANGED: &'static str = "endpoint.status_changed";

    // Provider events
    pub const PROVIDER_CREATED: &'static str = "provider.created";
    pub const PROVIDER_DELETED: &'static str = "provider.deleted";
    pub const PROVIDER_ERROR: &'static str = "provider.error";

    // Organization events
    pub const ORG_MEMBER_ADDED: &'static str = "organization.member.added";
    pub const ORG_MEMBER_REMOVED: &'static str = "organization.member.removed";

    // All events (for subscribing to everything)
    pub const ALL: &'static str = "*";
}

/// Webhook delivery status values.
pub struct DeliveryStatus;

impl DeliveryStatus {
    pub const PENDING: &'static str = "pending";
    pub const SUCCESS: &'static str = "success";
    pub const FAILED: &'static str = "failed";
    pub const RETRYING: &'static str = "retrying";
}
