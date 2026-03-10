//! Webhook management API handlers.
//!
//! REST API endpoints for webhook operations:
//! - POST /webhooks - Create webhook
//! - GET /webhooks - List webhooks
//! - GET /webhooks/:id - Get webhook
//! - PATCH /webhooks/:id - Update webhook
//! - DELETE /webhooks/:id - Delete webhook
//! - POST /webhooks/:id/test - Test webhook
//! - GET /webhooks/:id/deliveries - List deliveries
//! - GET /webhooks/:id/deliveries/:delivery_id - Get delivery
//!
//! Note: The delivery listing/detail endpoints are API-only and not currently
//! used by the dashboard UI.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CreateWebhookRequest, DeliveryListResponse, DeliveryResponse, ListDeliveriesParams,
    ListWebhooksParams, TestWebhookResponse, UpdateWebhookRequest, WebhookListResponse,
    WebhookResponse, WebhookWithSecretResponse,
};
use crate::error::{ConsoleError, ConsoleResult};
use crate::middleware::{FallbackWorkspaceId, StrictWorkspaceId, UserContext};
use crate::service::{
    CreateWebhookParams, ListDeliveriesQuery, ListWebhooksQuery, UpdateWebhookParams,
};
use crate::state::AppState;

/// Create webhook routes.
pub fn webhook_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/webhooks", post(create_webhook))
        .route("/webhooks", get(list_webhooks))
        .route("/webhooks/{id}", get(get_webhook))
        .route("/webhooks/{id}", patch(update_webhook))
        .route("/webhooks/{id}", delete(delete_webhook))
        .route("/webhooks/{id}/test", post(test_webhook))
        .route("/webhooks/{id}/deliveries", get(list_deliveries))
        .route("/webhooks/{id}/deliveries/{delivery_id}", get(get_delivery))
}

/// POST /webhooks
///
/// Create a new webhook.
async fn create_webhook(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<CreateWebhookRequest>,
) -> ConsoleResult<Json<WebhookWithSecretResponse>> {
    if req.name.trim().is_empty() {
        return Err(ConsoleError::validation_error("webhook name is required"));
    }
    if req.url.trim().is_empty() {
        return Err(ConsoleError::validation_error("webhook URL is required"));
    }
    if !req.url.starts_with("http://") && !req.url.starts_with("https://") {
        return Err(ConsoleError::validation_error(
            "webhook URL must start with http:// or https://",
        ));
    }
    if let Some(timeout) = req.timeout_seconds {
        if timeout <= 0 {
            return Err(ConsoleError::validation_error(
                "timeout_seconds must be greater than 0",
            ));
        }
    }

    let service = state.webhook_service.clone();

    let params = CreateWebhookParams {
        name: req.name,
        url: req.url,
        secret: req.secret,
        events: req.events,
        retry_count: req.retry_count,
        timeout_seconds: req.timeout_seconds,
        headers: req.headers,
    };

    let organization_id = user.org_id.clone().unwrap_or_else(|| user.user_id.clone());
    let creator_id = user.user_id.clone();

    let webhook = service
        .create_webhook(&workspace_id, &organization_id, &creator_id, params)
        .await?;

    Ok(Json(WebhookWithSecretResponse::from(webhook)))
}

/// GET /webhooks
///
/// List webhooks.
async fn list_webhooks(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListWebhooksParams>,
) -> ConsoleResult<Json<WebhookListResponse>> {
    let service = state.webhook_service.clone();

    let query = ListWebhooksQuery {
        enabled: params.enabled,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.list_webhooks(&workspace_id, query).await?;

    Ok(Json(WebhookListResponse::from(result)))
}

/// GET /webhooks/:id
///
/// Get a webhook by ID.
async fn get_webhook(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<WebhookResponse>> {
    let service = state.webhook_service.clone();
    let webhook = service.get_webhook(&workspace_id, &id).await?;
    Ok(Json(WebhookResponse::from(webhook)))
}

/// PATCH /webhooks/:id
///
/// Update a webhook.
async fn update_webhook(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdateWebhookRequest>,
) -> ConsoleResult<Json<WebhookResponse>> {
    let service = state.webhook_service.clone();

    let params = UpdateWebhookParams {
        name: req.name,
        url: req.url,
        secret: req.secret,
        events: req.events,
        enabled: req.enabled,
        retry_count: req.retry_count,
        timeout_seconds: req.timeout_seconds,
        headers: req.headers,
    };

    let webhook = service.update_webhook(&workspace_id, &id, params).await?;

    Ok(Json(WebhookResponse::from(webhook)))
}

/// DELETE /webhooks/:id
///
/// Delete a webhook.
async fn delete_webhook(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.webhook_service.clone();
    service.delete_webhook(&workspace_id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /webhooks/:id/test
///
/// Test a webhook by sending a test event.
async fn test_webhook(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<TestWebhookResponse>> {
    let service = state.webhook_service.clone();
    let result = service.test_webhook(&workspace_id, &id).await?;
    Ok(Json(TestWebhookResponse::from(result)))
}

/// GET /webhooks/:id/deliveries
///
/// List deliveries for a webhook.
async fn list_deliveries(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<ListDeliveriesParams>,
) -> ConsoleResult<Json<DeliveryListResponse>> {
    let service = state.webhook_service.clone();

    let query = ListDeliveriesQuery {
        status: params.status,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.list_deliveries(&workspace_id, &id, query).await?;

    Ok(Json(DeliveryListResponse::from(result)))
}

/// GET /webhooks/:id/deliveries/:delivery_id
///
/// Get a specific delivery.
async fn get_delivery(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path((id, delivery_id)): Path<(String, i64)>,
) -> ConsoleResult<Json<DeliveryResponse>> {
    let service = state.webhook_service.clone();
    let delivery = service
        .get_delivery(&workspace_id, &id, delivery_id)
        .await?;
    Ok(Json(DeliveryResponse::from(delivery)))
}
