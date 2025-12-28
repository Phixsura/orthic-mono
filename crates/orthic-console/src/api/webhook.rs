//! Webhook management API handlers.
//!
//! REST API endpoints for webhook operations:
//! - POST /api/webhooks - Create webhook
//! - GET /api/webhooks - List webhooks
//! - GET /api/webhooks/:id - Get webhook
//! - PATCH /api/webhooks/:id - Update webhook
//! - DELETE /api/webhooks/:id - Delete webhook
//! - POST /api/webhooks/:id/test - Test webhook
//! - GET /api/webhooks/:id/deliveries - List deliveries
//! - GET /api/webhooks/:id/deliveries/:delivery_id - Get delivery

use axum::{
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CreateWebhookRequest, DeliveryListResponse, DeliveryResponse, ListDeliveriesParams,
    ListWebhooksParams, TestWebhookResponse, UpdateWebhookRequest, WebhookListResponse,
    WebhookResponse, WebhookWithSecretResponse,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::{
    CreateWebhookParams, ListDeliveriesQuery, ListWebhooksQuery, UpdateWebhookParams,
    WebhookService,
};
use crate::state::AppState;

/// Create webhook routes.
pub fn webhook_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/webhooks", post(create_webhook))
        .route("/api/webhooks", get(list_webhooks))
        .route("/api/webhooks/{id}", get(get_webhook))
        .route("/api/webhooks/{id}", patch(update_webhook))
        .route("/api/webhooks/{id}", delete(delete_webhook))
        .route("/api/webhooks/{id}/test", post(test_webhook))
        .route("/api/webhooks/{id}/deliveries", get(list_deliveries))
        .route(
            "/api/webhooks/{id}/deliveries/{delivery_id}",
            get(get_delivery),
        )
}

/// POST /api/webhooks
///
/// Create a new webhook.
async fn create_webhook(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<CreateWebhookRequest>,
) -> ConsoleResult<Json<WebhookWithSecretResponse>> {
    let service = WebhookService::new(state.store.clone());

    let params = CreateWebhookParams {
        name: req.name,
        url: req.url,
        secret: req.secret,
        events: req.events,
        retry_count: req.retry_count,
        timeout_seconds: req.timeout_seconds,
        headers: req.headers,
    };

    let webhook = service.create_webhook(&user.user_id, params).await?;

    Ok(Json(WebhookWithSecretResponse::from(webhook)))
}

/// GET /api/webhooks
///
/// List webhooks.
async fn list_webhooks(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListWebhooksParams>,
) -> ConsoleResult<Json<WebhookListResponse>> {
    let service = WebhookService::new(state.store.clone());

    let query = ListWebhooksQuery {
        enabled: params.enabled,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.list_webhooks(&user.user_id, query).await?;

    Ok(Json(WebhookListResponse::from(result)))
}

/// GET /api/webhooks/:id
///
/// Get a webhook by ID.
async fn get_webhook(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<WebhookResponse>> {
    let service = WebhookService::new(state.store.clone());
    let webhook = service.get_webhook(&user.user_id, &id).await?;
    Ok(Json(WebhookResponse::from(webhook)))
}

/// PATCH /api/webhooks/:id
///
/// Update a webhook.
async fn update_webhook(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(req): Json<UpdateWebhookRequest>,
) -> ConsoleResult<Json<WebhookResponse>> {
    let service = WebhookService::new(state.store.clone());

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

    let webhook = service.update_webhook(&user.user_id, &id, params).await?;

    Ok(Json(WebhookResponse::from(webhook)))
}

/// DELETE /api/webhooks/:id
///
/// Delete a webhook.
async fn delete_webhook(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<()> {
    let service = WebhookService::new(state.store.clone());
    service.delete_webhook(&user.user_id, &id).await?;
    Ok(())
}

/// POST /api/webhooks/:id/test
///
/// Test a webhook by sending a test event.
async fn test_webhook(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<TestWebhookResponse>> {
    let service = WebhookService::new(state.store.clone());
    let result = service.test_webhook(&user.user_id, &id).await?;
    Ok(Json(TestWebhookResponse::from(result)))
}

/// GET /api/webhooks/:id/deliveries
///
/// List deliveries for a webhook.
async fn list_deliveries(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Query(params): Query<ListDeliveriesParams>,
) -> ConsoleResult<Json<DeliveryListResponse>> {
    let service = WebhookService::new(state.store.clone());

    let query = ListDeliveriesQuery {
        status: params.status,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.list_deliveries(&user.user_id, &id, query).await?;

    Ok(Json(DeliveryListResponse::from(result)))
}

/// GET /api/webhooks/:id/deliveries/:delivery_id
///
/// Get a specific delivery.
async fn get_delivery(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path((id, delivery_id)): Path<(String, i64)>,
) -> ConsoleResult<Json<DeliveryResponse>> {
    let service = WebhookService::new(state.store.clone());
    let delivery = service
        .get_delivery(&user.user_id, &id, delivery_id)
        .await?;
    Ok(Json(DeliveryResponse::from(delivery)))
}
