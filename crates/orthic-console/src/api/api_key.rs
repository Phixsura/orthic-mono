//! API Key management endpoints.
//!
//! RESTful API for managing API keys:
//! - POST   /keys           - Create a new key
//! - GET    /keys           - List keys
//! - GET    /keys/:id       - Get key details
//! - PATCH  /keys/:id       - Update key
//! - DELETE /keys/:id       - Delete/revoke key
//! - POST   /keys/:id/rotate - Rotate key secret

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use orthic_telemetry::{debug_, info_};
use std::sync::Arc;

use crate::dto::{
    ApiKeyListResponse, ApiKeyResponse, ApiKeyWithSecretResponse, CreateApiKeyRequest,
    ListApiKeysParams, UpdateApiKeyRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::{FallbackWorkspaceId, StrictWorkspaceId, UserContext};
use crate::state::AppState;

/// Create API Key management routes.
pub fn api_key_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/keys", post(create_api_key))
        .route("/keys", get(list_api_keys))
        .route("/keys/{id}", get(get_api_key))
        .route("/keys/{id}", patch(update_api_key))
        .route("/keys/{id}", delete(delete_api_key))
        .route("/keys/{id}/rotate", post(rotate_api_key))
}

/// Create a new API key.
///
/// POST /keys
///
/// Returns the created key with its secret (only shown once).
async fn create_api_key(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateApiKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, name = ?request.name, "Create API key request");

    let service = state.api_key_service.clone();

    let organization_id = user.org_id.clone().unwrap_or_else(|| user.user_id.clone());
    let creator_id = user.user_id.clone();

    let params = request.into_params(workspace_id, organization_id, creator_id);

    let key_with_secret = service.create(params).await?;

    info_!(user_id = %user.user_id, key_id = %key_with_secret.key.id, "API key created");
    let response = ApiKeyWithSecretResponse {
        key: ApiKeyResponse::from(key_with_secret.key),
        secret: key_with_secret.secret,
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// List API keys for the current workspace.
///
/// GET /keys
///
/// Query parameters:
/// - enabled: Filter by enabled status
/// - name: Filter by name (partial match)
/// - page: Page number (1-based)
/// - perPage: Items per page
async fn list_api_keys(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListApiKeysParams>,
) -> ConsoleResult<impl IntoResponse> {
    debug_!(user_id = %user.user_id, "List API keys request");

    let service = state.api_key_service.clone();

    let paginated = service.list(&workspace_id, params.into()).await?;

    debug_!(user_id = %user.user_id, workspace_id = %workspace_id, count = paginated.items.len(), "API keys listed");
    let response = ApiKeyListResponse::from(paginated);

    Ok(Json(response))
}

/// Get a single API key by ID.
///
/// GET /keys/:id
async fn get_api_key(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    debug_!(user_id = %user.user_id, key_id = %id, "Get API key request");

    let service = state.api_key_service.clone();

    let key = service.get(&workspace_id, &id).await?;

    Ok(Json(ApiKeyResponse::from(key)))
}

/// Update an API key.
///
/// PATCH /keys/:id
async fn update_api_key(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateApiKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, key_id = %id, "Update API key request");

    let service = state.api_key_service.clone();

    let key = service.update(&workspace_id, &id, request.into()).await?;

    info_!(user_id = %user.user_id, key_id = %id, "API key updated");
    Ok(Json(ApiKeyResponse::from(key)))
}

/// Delete/revoke an API key.
///
/// DELETE /keys/:id
///
/// This performs a soft delete (disables the key).
async fn delete_api_key(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, key_id = %id, "Delete API key request");

    let service = state.api_key_service.clone();

    service.revoke(&workspace_id, &id).await?;

    info_!(user_id = %user.user_id, key_id = %id, "API key revoked");
    Ok(StatusCode::NO_CONTENT)
}

/// Rotate an API key's secret.
///
/// POST /keys/:id/rotate
///
/// Creates a new key with the same configuration and revokes the old one.
/// Returns the new key with its secret (only shown once).
async fn rotate_api_key(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, key_id = %id, "Rotate API key request");

    let service = state.api_key_service.clone();

    let key_with_secret = service.rotate(&workspace_id, &id).await?;

    info_!(user_id = %user.user_id, old_key_id = %id, new_key_id = %key_with_secret.key.id, "API key rotated");
    let response = ApiKeyWithSecretResponse {
        key: ApiKeyResponse::from(key_with_secret.key),
        secret: key_with_secret.secret,
    };

    Ok((StatusCode::CREATED, Json(response)))
}
