//! Endpoint management endpoints.
//!
//! RESTful API for managing LLM endpoints:
//! - POST   /api/endpoints           - Create a new endpoint
//! - GET    /api/endpoints           - List endpoints
//! - GET    /api/endpoints/:id       - Get endpoint details
//! - PATCH  /api/endpoints/:id       - Update endpoint
//! - DELETE /api/endpoints/:id       - Delete endpoint

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CreateEndpointRequest, EndpointListResponse, EndpointResponse, ListEndpointsParams,
    UpdateEndpointRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::EndpointService;
use crate::state::AppState;

/// Create Endpoint management routes.
pub fn endpoint_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/endpoints", post(create_endpoint))
        .route("/api/endpoints", get(list_endpoints))
        .route("/api/endpoints/{id}", get(get_endpoint))
        .route("/api/endpoints/{id}", patch(update_endpoint))
        .route("/api/endpoints/{id}", delete(delete_endpoint))
}

/// Create a new endpoint.
///
/// POST /api/endpoints
///
/// Requires the referenced provider to exist.
async fn create_endpoint(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateEndpointRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = EndpointService::new(state.store.clone());

    let params = request.into_params(
        user.user_id.clone(),
        "user".to_string(),
        user.org_id.clone(),
    );

    let endpoint = service.create(params).await?;

    Ok((StatusCode::CREATED, Json(EndpointResponse::from(endpoint))))
}

/// List endpoints for the current user.
///
/// GET /api/endpoints
///
/// Query parameters:
/// - enabled: Filter by enabled status
/// - providerId: Filter by provider ID
/// - model: Filter by model name (partial match)
/// - page: Page number (1-based)
/// - perPage: Items per page
async fn list_endpoints(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListEndpointsParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = EndpointService::new(state.store.clone());

    let paginated = service.list(&user.user_id, params.into()).await?;

    let response = EndpointListResponse::from(paginated);

    Ok(Json(response))
}

/// Get a single endpoint by ID.
///
/// GET /api/endpoints/:id
async fn get_endpoint(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = EndpointService::new(state.store.clone());

    let endpoint = service.get(&user.user_id, &id).await?;

    Ok(Json(EndpointResponse::from(endpoint)))
}

/// Update an endpoint.
///
/// PATCH /api/endpoints/:id
async fn update_endpoint(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateEndpointRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = EndpointService::new(state.store.clone());

    let endpoint = service.update(&user.user_id, &id, request.into()).await?;

    Ok(Json(EndpointResponse::from(endpoint)))
}

/// Delete an endpoint.
///
/// DELETE /api/endpoints/:id
///
/// Will fail if the endpoint has associated API keys.
async fn delete_endpoint(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = EndpointService::new(state.store.clone());

    service.delete(&user.user_id, &id).await?;

    Ok(StatusCode::NO_CONTENT)
}
