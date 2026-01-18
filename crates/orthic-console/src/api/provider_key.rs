//! Provider Key management endpoints.
//!
//! RESTful API for managing provider keys:
//! - GET    /providers/:id/keys                - List keys for a provider
//! - POST   /providers/:id/keys                - Create a new key
//! - GET    /providers/:id/keys/:key_id        - Get a specific key
//! - PATCH  /providers/:id/keys/:key_id        - Update a key
//! - DELETE /providers/:id/keys/:key_id        - Delete a key
//! - POST   /providers/:id/keys/:key_id/rotate - Rotate a key
//! - PATCH  /providers/:id/key-selection       - Update key selection mode

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use orthic_telemetry::{debug_, info_};
use std::sync::Arc;

use crate::dto::{
    CreateProviderKeyRequest, ProviderKeyListResponse, ProviderKeyResponse,
    ProviderKeyWithSecretResponse, RotateProviderKeyRequest, UpdateKeySelectionRequest,
    UpdateProviderKeyRequest,
};
use crate::error::{ConsoleError, ConsoleResult};
use crate::middleware::UserContext;
use crate::service::{CreateProviderKeyParams, ProviderKeyService, UpdateProviderKeyParams};
use crate::state::AppState;

/// Create Provider Key management routes.
///
/// These routes are nested under /providers/:id/keys
pub fn provider_key_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Key management
        .route("/providers/{id}/keys", get(list_provider_keys))
        .route("/providers/{id}/keys", post(create_provider_key))
        .route("/providers/{id}/keys/{key_id}", get(get_provider_key))
        .route("/providers/{id}/keys/{key_id}", patch(update_provider_key))
        .route(
            "/providers/{id}/keys/{key_id}",
            delete(delete_provider_key),
        )
        .route(
            "/providers/{id}/keys/{key_id}/rotate",
            post(rotate_provider_key),
        )
        // Key selection mode
        .route(
            "/providers/{id}/key-selection",
            patch(update_key_selection),
        )
}

/// List all keys for a provider.
///
/// GET /providers/:id/keys
async fn list_provider_keys(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(provider_id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    debug_!(user_id = %user.user_id, provider_id = %provider_id, "List provider keys request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    let (keys, selection_mode) = service.list(&workspace_id, &provider_id).await?;

    debug_!(provider_id = %provider_id, key_count = keys.len(), "Provider keys listed");

    Ok(Json(ProviderKeyListResponse {
        keys: keys.into_iter().map(ProviderKeyResponse::from).collect(),
        selection_mode: selection_mode.into(),
    }))
}

/// Create a new provider key.
///
/// POST /providers/:id/keys
async fn create_provider_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(provider_id): Path<String>,
    Json(request): Json<CreateProviderKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, provider_id = %provider_id, name = %request.name, "Create provider key request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;
    let organization_id = user
        .org_id
        .clone()
        .ok_or_else(ConsoleError::org_context_missing)?;

    // Store the raw API key before creating
    let raw_api_key = request.api_key.clone();

    let params = CreateProviderKeyParams {
        name: request.name,
        description: request.description,
        api_key: request.api_key,
        enabled: request.enabled,
        weight: request.weight,
        priority: request.priority,
        rate_limit_rpm: request.rate_limit_rpm,
        rate_limit_tpm: request.rate_limit_tpm,
        rate_limit_rpd: request.rate_limit_rpd,
        rate_limit_tpd: request.rate_limit_tpd,
        max_cost_usd: request.max_cost_usd,
    };

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    let key = service
        .create(
            &workspace_id,
            &organization_id,
            &provider_id,
            &user.user_id,
            params,
        )
        .await?;

    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key.id, "Provider key created");

    // Return the key with the raw API key (only shown once)
    Ok((
        StatusCode::CREATED,
        Json(ProviderKeyWithSecretResponse {
            key: ProviderKeyResponse::from(key),
            api_key: raw_api_key,
        }),
    ))
}

/// Get a specific provider key.
///
/// GET /providers/:id/keys/:key_id
async fn get_provider_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path((provider_id, key_id)): Path<(String, String)>,
) -> ConsoleResult<impl IntoResponse> {
    debug_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Get provider key request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    let key = service.get(&workspace_id, &provider_id, &key_id).await?;

    Ok(Json(ProviderKeyResponse::from(key)))
}

/// Update a provider key.
///
/// PATCH /providers/:id/keys/:key_id
async fn update_provider_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path((provider_id, key_id)): Path<(String, String)>,
    Json(request): Json<UpdateProviderKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Update provider key request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let params = UpdateProviderKeyParams {
        name: request.name,
        description: request.description,
        enabled: request.enabled,
        weight: request.weight,
        priority: request.priority,
        rate_limit_rpm: request.rate_limit_rpm,
        rate_limit_tpm: request.rate_limit_tpm,
        rate_limit_rpd: request.rate_limit_rpd,
        rate_limit_tpd: request.rate_limit_tpd,
        max_cost_usd: request.max_cost_usd,
    };

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    let key = service
        .update(&workspace_id, &provider_id, &key_id, params)
        .await?;

    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Provider key updated");

    Ok(Json(ProviderKeyResponse::from(key)))
}

/// Delete a provider key.
///
/// DELETE /providers/:id/keys/:key_id
async fn delete_provider_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path((provider_id, key_id)): Path<(String, String)>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Delete provider key request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    service
        .delete(&workspace_id, &provider_id, &key_id)
        .await?;

    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Provider key deleted");

    Ok(StatusCode::NO_CONTENT)
}

/// Rotate a provider key (replace the API key).
///
/// POST /providers/:id/keys/:key_id/rotate
async fn rotate_provider_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path((provider_id, key_id)): Path<(String, String)>,
    Json(request): Json<RotateProviderKeyRequest>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Rotate provider key request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;
    let organization_id = user
        .org_id
        .clone()
        .ok_or_else(ConsoleError::org_context_missing)?;

    let raw_api_key = request.api_key.clone();

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    let key = service
        .rotate(
            &workspace_id,
            &organization_id,
            &provider_id,
            &key_id,
            &request.api_key,
        )
        .await?;

    info_!(user_id = %user.user_id, provider_id = %provider_id, key_id = %key_id, "Provider key rotated");

    // Return the key with the raw API key (only shown once)
    Ok(Json(ProviderKeyWithSecretResponse {
        key: ProviderKeyResponse::from(key),
        api_key: raw_api_key,
    }))
}

/// Update provider's key selection mode.
///
/// PATCH /providers/:id/key-selection
async fn update_key_selection(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(provider_id): Path<String>,
    Json(request): Json<UpdateKeySelectionRequest>,
) -> ConsoleResult<impl IntoResponse> {
    info_!(user_id = %user.user_id, provider_id = %provider_id, mode = ?request.mode, "Update key selection mode request");

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let service = ProviderKeyService::new(state.store.clone(), state.encryption.clone());
    service
        .update_selection_mode(&workspace_id, &provider_id, request.mode.into())
        .await?;

    info_!(user_id = %user.user_id, provider_id = %provider_id, "Key selection mode updated");

    Ok(StatusCode::NO_CONTENT)
}
