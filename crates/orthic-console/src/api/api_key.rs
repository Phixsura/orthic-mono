//! API Key management endpoints.
//!
//! RESTful API for managing API keys:
//! - POST   /api/keys           - Create a new key
//! - GET    /api/keys           - List keys
//! - GET    /api/keys/:id       - Get key details
//! - PATCH  /api/keys/:id       - Update key
//! - DELETE /api/keys/:id       - Delete/revoke key
//! - POST   /api/keys/:id/rotate - Rotate key secret

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    ApiKeyListResponse, ApiKeyResponse, ApiKeyWithSecretResponse, CreateApiKeyRequest,
    ListApiKeysParams, UpdateApiKeyRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::ApiKeyService;
use crate::state::AppState;

/// Create API Key management routes.
pub fn api_key_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/keys", post(create_api_key))
        .route("/api/keys", get(list_api_keys))
        .route("/api/keys/{id}", get(get_api_key))
        .route("/api/keys/{id}", patch(update_api_key))
        .route("/api/keys/{id}", delete(delete_api_key))
        .route("/api/keys/{id}/rotate", post(rotate_api_key))
}

/// Create a new API key.
///
/// POST /api/keys
///
/// Returns the created key with its secret (only shown once).
async fn create_api_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateApiKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ApiKeyService::new(state.store.clone());

    let params = request.into_params(
        user.user_id.clone(),
        "user".to_string(),
        user.org_id.clone(),
    );

    let key_with_secret = service.create(params).await?;

    let response = ApiKeyWithSecretResponse {
        key: ApiKeyResponse::from(key_with_secret.key),
        secret: key_with_secret.secret,
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// List API keys for the current user.
///
/// GET /api/keys
///
/// Query parameters:
/// - enabled: Filter by enabled status
/// - name: Filter by name (partial match)
/// - page: Page number (1-based)
/// - perPage: Items per page
async fn list_api_keys(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListApiKeysParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ApiKeyService::new(state.store.clone());

    let paginated = service.list(&user.user_id, params.into()).await?;

    let response = ApiKeyListResponse::from(paginated);

    Ok(Json(response))
}

/// Get a single API key by ID.
///
/// GET /api/keys/:id
async fn get_api_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ApiKeyService::new(state.store.clone());

    let key = service.get(&user.user_id, &id).await?;

    Ok(Json(ApiKeyResponse::from(key)))
}

/// Update an API key.
///
/// PATCH /api/keys/:id
async fn update_api_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateApiKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ApiKeyService::new(state.store.clone());

    let key = service.update(&user.user_id, &id, request.into()).await?;

    Ok(Json(ApiKeyResponse::from(key)))
}

/// Delete/revoke an API key.
///
/// DELETE /api/keys/:id
///
/// This performs a soft delete (disables the key).
async fn delete_api_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ApiKeyService::new(state.store.clone());

    service.revoke(&user.user_id, &id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Rotate an API key's secret.
///
/// POST /api/keys/:id/rotate
///
/// Creates a new key with the same configuration and revokes the old one.
/// Returns the new key with its secret (only shown once).
async fn rotate_api_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ApiKeyService::new(state.store.clone());

    let key_with_secret = service.rotate(&user.user_id, &id).await?;

    let response = ApiKeyWithSecretResponse {
        key: ApiKeyResponse::from(key_with_secret.key),
        secret: key_with_secret.secret,
    };

    Ok((StatusCode::CREATED, Json(response)))
}
