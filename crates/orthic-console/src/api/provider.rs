//! Provider management endpoints.
//!
//! RESTful API for managing LLM providers:
//! - POST   /api/providers           - Create a new BYOK provider
//! - GET    /api/providers           - List providers (platform + BYOK)
//! - GET    /api/providers/:id       - Get provider details
//! - PATCH  /api/providers/:id       - Update provider (BYOK only)
//! - DELETE /api/providers/:id       - Delete provider (BYOK only)

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CreateProviderRequest, ListProvidersParams, ProviderListResponse, ProviderResponse,
    UpdateProviderRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::ProviderService;
use crate::state::AppState;

/// Create Provider management routes.
pub fn provider_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/providers", post(create_provider))
        .route("/api/providers", get(list_providers))
        .route("/api/providers/{id}", get(get_provider))
        .route("/api/providers/{id}", patch(update_provider))
        .route("/api/providers/{id}", delete(delete_provider))
}

/// Create a new BYOK provider.
///
/// POST /api/providers
///
/// Creates a Bring Your Own Key (BYOK) provider with the user's API key.
async fn create_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateProviderRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ProviderService::new(state.store.clone());

    let params = request.into_params(
        user.user_id.clone(),
        "user".to_string(),
        user.org_id.clone(),
    );

    let provider = service.create(params).await?;

    Ok((StatusCode::CREATED, Json(ProviderResponse::from(provider))))
}

/// List providers for the current user.
///
/// GET /api/providers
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
    let service = ProviderService::new(state.store.clone());

    let paginated = service.list(&user.user_id, params.into()).await?;

    let response = ProviderListResponse::from(paginated);

    Ok(Json(response))
}

/// Get a single provider by ID.
///
/// GET /api/providers/:id
///
/// Returns the provider if it's a platform provider or owned by the user.
async fn get_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ProviderService::new(state.store.clone());

    let provider = service.get(&user.user_id, &id).await?;

    Ok(Json(ProviderResponse::from(provider)))
}

/// Update a provider.
///
/// PATCH /api/providers/:id
///
/// Only BYOK providers owned by the user can be updated.
/// Platform providers cannot be modified.
async fn update_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateProviderRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ProviderService::new(state.store.clone());

    let provider = service.update(&user.user_id, &id, request.into()).await?;

    Ok(Json(ProviderResponse::from(provider)))
}

/// Delete a provider.
///
/// DELETE /api/providers/:id
///
/// Only BYOK providers owned by the user can be deleted.
/// Will fail if the provider has associated endpoints.
async fn delete_provider(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = ProviderService::new(state.store.clone());

    service.delete(&user.user_id, &id).await?;

    Ok(StatusCode::NO_CONTENT)
}
