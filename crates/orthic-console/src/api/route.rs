//! Route management endpoints.
//!
//! RESTful API for managing LLM routes and their configs:
//! - POST   /routes                    - Create a new route
//! - GET    /routes                    - List routes
//! - GET    /routes/:id                - Get route details with all configs
//! - PATCH  /routes/:id                - Update route
//! - DELETE /routes/:id                - Delete route (cascades to configs)
//!
//! Route configs:
//! - POST   /routes/:id/configs        - Create a new config
//! - GET    /routes/:id/configs/:cid   - Get config details
//! - PATCH  /routes/:id/configs/:cid   - Update config
//! - DELETE /routes/:id/configs/:cid   - Delete config
//! - POST   /routes/:id/configs/:cid/copy    - Copy config with new tag
//! - POST   /routes/:id/configs/:cid/promote - Promote config to 'latest'

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CopyRouteConfigRequest, CreateRouteConfigRequest, CreateRouteRequest, ListRoutesParams,
    RouteConfigResponse, RouteListResponse, RouteResponse, RouteWithConfigsResponse,
    UpdateRouteConfigRequest, UpdateRouteRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::RouteService;
use crate::state::AppState;

/// Create Route management routes.
pub fn route_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Route CRUD
        .route("/routes", post(create_route))
        .route("/routes", get(list_routes))
        .route("/routes/{id}", get(get_route))
        .route("/routes/{id}", patch(update_route))
        .route("/routes/{id}", delete(delete_route))
        // RouteConfig CRUD
        .route("/routes/{id}/configs", post(create_route_config))
        .route("/routes/{id}/configs/{config_id}", get(get_route_config))
        .route(
            "/routes/{id}/configs/{config_id}",
            patch(update_route_config),
        )
        .route(
            "/routes/{id}/configs/{config_id}",
            delete(delete_route_config),
        )
        // Config operations
        .route(
            "/routes/{id}/configs/{config_id}/copy",
            post(copy_route_config),
        )
        .route(
            "/routes/{id}/configs/{config_id}/promote",
            post(promote_route_config),
        )
}

// ============================================================
// Route Handlers
// ============================================================

/// Create a new route.
///
/// POST /routes
///
/// Optionally creates an initial config with the 'latest' tag.
async fn create_route(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateRouteRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    // Use workspace_id from JWT claims with fallback chain
    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());
    let organization_id = user.org_id.clone().unwrap_or_else(|| user.user_id.clone());
    let creator_id = user.user_id.clone();

    let params = request.into_params(workspace_id, organization_id, creator_id);

    let route_with_configs = service.create(params).await?;

    Ok((
        StatusCode::CREATED,
        Json(RouteWithConfigsResponse::from(route_with_configs)),
    ))
}

/// List routes for the current workspace.
///
/// GET /routes
///
/// Query parameters:
/// - enabled: Filter by enabled status
/// - name: Filter by name (partial match)
/// - page: Page number (1-based)
/// - perPage: Items per page
async fn list_routes(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListRoutesParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    // Use workspace_id from JWT claims with fallback
    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    let paginated = service.list(&workspace_id, params.into()).await?;

    let response = RouteListResponse::from(paginated);

    Ok(Json(response))
}

/// Get a single route by ID with all its configs.
///
/// GET /routes/:id
async fn get_route(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    let route_with_configs = service.get(&workspace_id, &id).await?;

    Ok(Json(RouteWithConfigsResponse::from(route_with_configs)))
}

/// Update a route.
///
/// PATCH /routes/:id
async fn update_route(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateRouteRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    let route = service.update(&workspace_id, &id, request.into_params()).await?;

    Ok(Json(RouteResponse::from(route)))
}

/// Delete a route and all its configs.
///
/// DELETE /routes/:id
async fn delete_route(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    service.delete(&workspace_id, &id).await?;

    Ok(StatusCode::NO_CONTENT)
}

// ============================================================
// RouteConfig Handlers
// ============================================================

/// Create a new config for a route.
///
/// POST /routes/:id/configs
async fn create_route_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(route_id): Path<String>,
    Json(request): Json<CreateRouteConfigRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());
    let creator_id = user.user_id.clone();

    let params = request.into_params(creator_id);

    let config = service
        .create_config(&workspace_id, &route_id, params)
        .await?;

    Ok((StatusCode::CREATED, Json(RouteConfigResponse::from(config))))
}

/// Path parameters for config operations.
#[derive(serde::Deserialize)]
struct ConfigPathParams {
    /// Route ID (used for path hierarchy, not directly accessed).
    #[allow(dead_code)]
    id: String,
    config_id: String,
}

/// Get a specific config.
///
/// GET /routes/:id/configs/:config_id
async fn get_route_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(params): Path<ConfigPathParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    let config = service.get_config(&workspace_id, &params.config_id).await?;

    Ok(Json(RouteConfigResponse::from(config)))
}

/// Update a config.
///
/// PATCH /routes/:id/configs/:config_id
async fn update_route_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(params): Path<ConfigPathParams>,
    Json(request): Json<UpdateRouteConfigRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    let config = service
        .update_config(&workspace_id, &params.config_id, request.into())
        .await?;

    Ok(Json(RouteConfigResponse::from(config)))
}

/// Delete a config.
///
/// DELETE /routes/:id/configs/:config_id
async fn delete_route_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(params): Path<ConfigPathParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());

    service
        .delete_config(&workspace_id, &params.config_id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Copy a config with a new tag.
///
/// POST /routes/:id/configs/:config_id/copy
async fn copy_route_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(params): Path<ConfigPathParams>,
    Json(request): Json<CopyRouteConfigRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());
    let creator_id = user.user_id.clone();

    let config = service
        .copy_config(&workspace_id, &params.config_id, &request.new_tag, &creator_id)
        .await?;

    Ok((StatusCode::CREATED, Json(RouteConfigResponse::from(config))))
}

/// Promote a config to 'latest' tag.
///
/// POST /routes/:id/configs/:config_id/promote
///
/// This copies the config to a new 'latest' config.
async fn promote_route_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(params): Path<ConfigPathParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = RouteService::new(state.store.clone());

    let workspace_id = user
        .workspace_id
        .clone()
        .or_else(|| user.org_id.clone())
        .unwrap_or_else(|| user.user_id.clone());
    let creator_id = user.user_id.clone();

    let config = service
        .promote_config(&workspace_id, &params.config_id, &creator_id)
        .await?;

    Ok(Json(RouteConfigResponse::from(config)))
}
