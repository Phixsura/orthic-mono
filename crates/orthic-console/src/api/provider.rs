//! Provider management endpoints.
//!
//! RESTful API for managing LLM providers:
//! - POST   /providers                      - Create a new BYOK provider
//! - GET    /providers                      - List providers (platform + BYOK)
//! - POST   /providers/test                 - Test provider connection
//! - GET    /providers/:id                  - Get provider details
//! - GET    /providers/:id/models           - List available models from API
//! - GET    /providers/:id/models/persisted - List persisted models from DB
//! - POST   /providers/:id/models/refresh   - Refresh models from provider API
//! - PATCH  /providers/:id/models/:model_id - Update model enabled status
//! - PATCH  /providers/:id/models/batch     - Batch update models enabled status
//! - PATCH  /providers/:id                  - Update provider (BYOK only)
//! - DELETE /providers/:id                  - Delete provider (BYOK only)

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
    BatchUpdateModelsRequest, CreateProviderRequest, ListModelsResponse, ListPersistedModelsParams,
    ListPersistedModelsResponse, ListProvidersParams, ProviderListResponse, ProviderModelResponse,
    ProviderResponse, RefreshModelsResponse, TestConnectionRequest, UpdateModelRequest,
    UpdateProviderRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::ProviderService;
use crate::state::AppState;

/// Create Provider management routes.
pub fn provider_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/providers", post(create_provider))
        .route("/providers", get(list_providers))
        .route("/providers/test", post(test_provider_connection))
        .route("/providers/{id}", get(get_provider))
        .route("/providers/{id}/models", get(list_provider_models))
        // Persisted models management
        .route(
            "/providers/{id}/models/persisted",
            get(list_persisted_models),
        )
        .route("/providers/{id}/models/refresh", post(refresh_models))
        .route(
            "/providers/{id}/models/{model_id}",
            patch(update_model_enabled),
        )
        .route("/providers/{id}/models/batch", patch(batch_update_models))
        .route("/providers/{id}", patch(update_provider))
        .route("/providers/{id}", delete(delete_provider))
}

/// Create a new BYOK provider.
///
/// POST /providers
///
/// Creates a Bring Your Own Key (BYOK) provider with the user's API key.
async fn create_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateProviderRequest>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    info_!(user_id = %user.user_id, name = %request.name, provider_type = %request.provider_type, "Create provider request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    // Require workspace_id and org_id from JWT claims - no fallback to user_id
    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;
    let organization_id = user
        .org_id
        .clone()
        .ok_or_else(ConsoleError::org_context_missing)?;
    let creator_id = user.user_id.clone();

    let provider_type = request.provider_type.clone();
    let params = request.into_params(workspace_id, organization_id, creator_id, &provider_type);

    let provider = service.create(params).await?;

    info_!(user_id = %user.user_id, provider_id = %provider.id, "Provider created");
    Ok((StatusCode::CREATED, Json(ProviderResponse::from(provider))))
}

/// List providers for the current user.
///
/// GET /providers
///
/// Returns both platform providers and user's BYOK providers.
///
/// Query parameters:
/// - source: Filter by source ("platform" or "byok")
/// - providerType: Filter by provider type (e.g., "openai", "anthropic")
/// - enabled: Filter by enabled status
/// - page: Page number (1-based)
/// - perPage: Items per page
async fn list_providers(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListProvidersParams>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    debug_!(user_id = %user.user_id, "List providers request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    // Require workspace_id from JWT claims
    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let paginated = service.list(&workspace_id, params.into()).await?;

    debug_!(user_id = %user.user_id, count = paginated.items.len(), "Providers listed");
    let response = ProviderListResponse::from(paginated);

    Ok(Json(response))
}

/// Get a single provider by ID.
///
/// GET /providers/:id
///
/// Returns the provider if it's a platform provider or owned by the workspace.
async fn get_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    debug_!(user_id = %user.user_id, provider_id = %id, "Get provider request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    // Require workspace_id from JWT claims
    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let provider = service.get(&workspace_id, &id).await?;

    Ok(Json(ProviderResponse::from(provider)))
}

/// Update a provider.
///
/// PATCH /providers/:id
///
/// Only BYOK providers owned by the workspace can be updated.
/// Platform providers cannot be modified.
async fn update_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateProviderRequest>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    info_!(user_id = %user.user_id, provider_id = %id, "Update provider request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    // Require workspace_id from JWT claims
    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let provider = service.update(&workspace_id, &id, request.into()).await?;

    info_!(user_id = %user.user_id, provider_id = %id, "Provider updated");
    Ok(Json(ProviderResponse::from(provider)))
}

/// Delete a provider.
///
/// DELETE /providers/:id
///
/// Only BYOK providers owned by the workspace can be deleted.
/// Will fail if the provider has associated endpoints.
async fn delete_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    info_!(user_id = %user.user_id, provider_id = %id, "Delete provider request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    // Require workspace_id from JWT claims
    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    service.delete(&workspace_id, &id).await?;

    info_!(user_id = %user.user_id, provider_id = %id, "Provider deleted");
    Ok(StatusCode::NO_CONTENT)
}

/// Test provider connection.
///
/// POST /providers/test
///
/// Tests connection to a provider using the provided credentials.
/// Returns list of available models if connection succeeds.
async fn test_provider_connection(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TestConnectionRequest>,
) -> impl IntoResponse {
    debug_!(mode = %request.mode, "Test provider connection request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());
    let base_url = request.resolved_base_url();
    let response = service
        .test_connection(&request.mode, &base_url, &request.api_key)
        .await;

    debug_!(mode = %request.mode, success = response.success, "Provider connection test completed");
    Json(response)
}

/// List models for a provider.
///
/// GET /providers/:id/models
///
/// Fetches the list of available models from the provider's API.
async fn list_provider_models(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    debug_!(user_id = %user.user_id, provider_id = %id, "List provider models request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    // Require workspace_id from JWT claims
    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let models = service.list_models(&workspace_id, &id).await?;

    debug_!(provider_id = %id, model_count = models.len(), "Provider models listed");
    Ok(Json(ListModelsResponse { models }))
}

// ========================================================
// Persisted Model Management Endpoints
// ========================================================

/// List persisted models for a provider.
///
/// GET /providers/:id/models/persisted
///
/// Returns models stored in the database (not fetched from provider API).
async fn list_persisted_models(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Query(params): Query<ListPersistedModelsParams>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    debug_!(user_id = %user.user_id, provider_id = %id, "List persisted models request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let models = service
        .list_persisted_models(&workspace_id, &id, params.enabled_only.unwrap_or(false))
        .await?;

    debug_!(provider_id = %id, model_count = models.len(), "Persisted models listed");
    Ok(Json(ListPersistedModelsResponse {
        models: models.into_iter().map(ProviderModelResponse::from).collect(),
    }))
}

/// Refresh models from provider API and persist them.
///
/// POST /providers/:id/models/refresh
///
/// Fetches models from the provider's API and stores them in the database.
async fn refresh_models(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    info_!(user_id = %user.user_id, provider_id = %id, "Refresh models request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let models = service.refresh_models(&workspace_id, &id).await?;

    info_!(provider_id = %id, model_count = models.len(), "Models refreshed");
    Ok(Json(RefreshModelsResponse {
        models: models.into_iter().map(ProviderModelResponse::from).collect(),
        refreshed_at: chrono::Utc::now(),
    }))
}

/// Update a model's enabled status.
///
/// PATCH /providers/:id/models/:model_id
async fn update_model_enabled(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path((provider_id, model_id)): Path<(String, String)>,
    Json(request): Json<UpdateModelRequest>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    info_!(user_id = %user.user_id, provider_id = %provider_id, model_id = %model_id, enabled = request.enabled, "Update model enabled request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let model = service
        .update_model_enabled(&workspace_id, &provider_id, &model_id, request.enabled)
        .await?;

    info_!(provider_id = %provider_id, model_id = %model_id, "Model enabled status updated");
    Ok(Json(ProviderModelResponse::from(model)))
}

/// Batch update models' enabled status.
///
/// PATCH /providers/:id/models/batch
async fn batch_update_models(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<BatchUpdateModelsRequest>,
) -> ConsoleResult<impl IntoResponse> {
    use crate::error::ConsoleError;

    info_!(user_id = %user.user_id, provider_id = %id, model_count = request.model_ids.len(), enabled = request.enabled, "Batch update models request");

    let service = ProviderService::new(state.store.clone(), state.encryption.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let updated = service
        .batch_update_models_enabled(&workspace_id, &id, &request.model_ids, request.enabled)
        .await?;

    info_!(provider_id = %id, updated_count = updated, "Models batch updated");
    Ok(StatusCode::NO_CONTENT)
}
