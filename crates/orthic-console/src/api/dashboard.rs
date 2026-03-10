//! Dashboard management endpoints.
//!
//! RESTful API for managing custom dashboards and projects:
//!
//! Dashboard Projects:
//! - POST   /dashboard-projects              - Create a new project
//! - GET    /dashboard-projects              - List projects
//! - GET    /dashboard-projects/:id          - Get project details
//! - PATCH  /dashboard-projects/:id          - Update project
//! - DELETE /dashboard-projects/:id          - Delete project (cascades to dashboards)
//!
//! Dashboards:
//! - POST   /dashboards                      - Create a new dashboard
//! - GET    /dashboards                      - List dashboards
//! - GET    /dashboards/:id                  - Get dashboard details
//! - PATCH  /dashboards/:id                  - Update dashboard
//! - DELETE /dashboards/:id                  - Delete dashboard
//! - POST   /dashboards/:id/duplicate        - Duplicate dashboard
//! - GET    /dashboards/:id/export           - Export as Grafana JSON
//! - POST   /dashboards/import               - Import Grafana JSON

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CreateDashboardProjectRequest, CreateDashboardRequest, CreateVersionRequest,
    DashboardListResponse, DashboardProjectListResponse, DashboardProjectResponse,
    DashboardResponse, DashboardSummaryResponse, DashboardVersionListItem,
    DashboardVersionListResponse, DashboardVersionResponse, DuplicateDashboardRequest,
    ExportDashboardResponse, ImportGrafanaDashboardRequest, ListDashboardsParams,
    ListVersionsParams, RestoreVersionRequest, UpdateDashboardProjectRequest,
    UpdateDashboardRequest,
};
use crate::error::{ConsoleError, ConsoleResult};
use crate::middleware::{FallbackWorkspaceId, StrictWorkspaceId, UserContext};
use crate::service::{
    CreateDashboardParams, CreateDashboardProjectParams, ListDashboardsQuery,
    UpdateDashboardParams, UpdateDashboardProjectParams,
};
use crate::state::AppState;

/// Create Dashboard management routes.
pub fn dashboard_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Dashboard Projects
        .route("/dashboard-projects", post(create_project))
        .route("/dashboard-projects", get(list_projects))
        .route("/dashboard-projects/{id}", get(get_project))
        .route("/dashboard-projects/{id}", patch(update_project))
        .route("/dashboard-projects/{id}", delete(delete_project))
        // Dashboards
        .route("/dashboards", post(create_dashboard))
        .route("/dashboards", get(list_dashboards))
        .route("/dashboards/import", post(import_grafana))
        .route("/dashboards/{id}", get(get_dashboard))
        .route("/dashboards/{id}", patch(update_dashboard))
        .route("/dashboards/{id}", delete(delete_dashboard))
        .route("/dashboards/{id}/duplicate", post(duplicate_dashboard))
        .route("/dashboards/{id}/export", get(export_grafana))
        // Dashboard Versions
        .route("/dashboards/{id}/versions", get(list_versions))
        .route("/dashboards/{id}/versions", post(create_version))
        .route("/dashboards/{id}/versions/{version}", get(get_version))
        .route("/dashboards/{id}/restore", post(restore_version))
}

// ============================================================
// Dashboard Project Handlers
// ============================================================

/// Create a new dashboard project.
///
/// POST /dashboard-projects
async fn create_project(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateDashboardProjectRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let organization_id = user.org_id.clone().unwrap_or_else(|| user.user_id.clone());

    let params = CreateDashboardProjectParams {
        name: request.name,
        description: request.description,
        workspace_id,
        organization_id,
        creator_id: user.user_id.clone(),
    };

    let project = service.create_project(params).await?;

    Ok((
        StatusCode::CREATED,
        Json(DashboardProjectResponse::from(project)),
    ))
}

/// List dashboard projects for the current workspace.
///
/// GET /dashboard-projects
async fn list_projects(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let projects_with_counts = service.list_projects_with_counts(&workspace_id).await?;

    let projects: Vec<DashboardProjectResponse> = projects_with_counts
        .into_iter()
        .map(|(project, count)| DashboardProjectResponse::from(project).with_dashboard_count(count))
        .collect();

    Ok(Json(DashboardProjectListResponse { projects }))
}

/// Get a dashboard project by ID.
///
/// GET /dashboard-projects/:id
async fn get_project(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let project = service.get_project(&workspace_id, &id).await?;

    Ok(Json(DashboardProjectResponse::from(project)))
}

/// Update a dashboard project.
///
/// PATCH /dashboard-projects/:id
async fn update_project(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateDashboardProjectRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let params = UpdateDashboardProjectParams {
        name: request.name,
        description: request.description,
    };

    let project = service.update_project(&workspace_id, &id, params).await?;

    Ok(Json(DashboardProjectResponse::from(project)))
}

/// Delete a dashboard project.
///
/// DELETE /dashboard-projects/:id
async fn delete_project(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    service.delete_project(&workspace_id, &id).await?;

    Ok(StatusCode::NO_CONTENT)
}

// ============================================================
// Dashboard Handlers
// ============================================================

/// Create a new dashboard.
///
/// POST /dashboards
async fn create_dashboard(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<CreateDashboardRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let organization_id = user.org_id.clone().unwrap_or_else(|| user.user_id.clone());

    let params = CreateDashboardParams {
        project_id: request.project_id,
        title: request.title,
        description: request.description,
        tags: request.tags,
        content: request.content,
        workspace_id,
        organization_id,
        creator_id: user.user_id.clone(),
    };

    let dashboard = service.create_dashboard(params).await?;

    Ok((
        StatusCode::CREATED,
        Json(DashboardResponse::from(dashboard)),
    ))
}

/// List dashboards for the current workspace.
///
/// GET /dashboards
///
/// Query parameters:
/// - project_id: Filter by project
/// - tag: Filter by tag
/// - title: Search by title (partial match)
async fn list_dashboards(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListDashboardsParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let query = ListDashboardsQuery {
        project_id: params.project_id,
        tag: params.tag,
        title: params.title,
    };

    let dashboards = service.list_dashboards(&workspace_id, query).await?;

    let summaries: Vec<DashboardSummaryResponse> = dashboards
        .into_iter()
        .map(DashboardSummaryResponse::from)
        .collect();

    Ok(Json(DashboardListResponse {
        dashboards: summaries,
    }))
}

/// Get a dashboard by ID.
///
/// GET /dashboards/:id
async fn get_dashboard(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let dashboard = service.get_dashboard(&id).await?;
    if dashboard.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    Ok(Json(DashboardResponse::from(dashboard)))
}

/// Update a dashboard.
///
/// PATCH /dashboards/:id
async fn update_dashboard(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<UpdateDashboardRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    // Verify workspace ownership
    let existing = service.get_dashboard(&id).await?;
    if existing.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let params = UpdateDashboardParams {
        project_id: request.project_id,
        title: request.title,
        description: request.description,
        tags: request.tags,
        content: request.content,
        updated_by: Some(user.user_id.clone()),
        expected_version: request.expected_version,
    };

    let dashboard = service.update_dashboard(&id, params).await?;

    Ok(Json(DashboardResponse::from(dashboard)))
}

/// Delete a dashboard.
///
/// DELETE /dashboards/:id
async fn delete_dashboard(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    // Verify workspace ownership
    let existing = service.get_dashboard(&id).await?;
    if existing.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    service.delete_dashboard(&id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Duplicate a dashboard.
///
/// POST /dashboards/:id/duplicate
async fn duplicate_dashboard(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<DuplicateDashboardRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    // Verify workspace ownership
    let existing = service.get_dashboard(&id).await?;
    if existing.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let dashboard = service
        .duplicate_dashboard(&id, &request.new_title, &user.user_id, request.project_id)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(DashboardResponse::from(dashboard)),
    ))
}

/// Import a Grafana dashboard.
///
/// POST /dashboards/import
async fn import_grafana(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(request): Json<ImportGrafanaDashboardRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let organization_id = user.org_id.clone().unwrap_or_else(|| user.user_id.clone());

    let dashboard = service
        .import_grafana(
            &workspace_id,
            &organization_id,
            &user.user_id,
            request.project_id,
            request.grafana_json,
            request.title,
        )
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(DashboardResponse::from(dashboard)),
    ))
}

/// Export a dashboard as Grafana JSON.
///
/// GET /dashboards/:id/export
async fn export_grafana(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let dashboard = service.get_dashboard(&id).await?;
    if dashboard.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let grafana_json = service.export_grafana(&id).await?;

    Ok(Json(ExportDashboardResponse { grafana_json }))
}

// ============================================================
// Dashboard Version Handlers
// ============================================================

/// List versions for a dashboard.
///
/// GET /dashboards/:id/versions
async fn list_versions(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<ListVersionsParams>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let dashboard = service.get_dashboard(&id).await?;
    if dashboard.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let versions = service.list_versions(&id, params.limit).await?;

    let items: Vec<DashboardVersionListItem> = versions.into_iter().map(|v| v.into()).collect();

    Ok(Json(DashboardVersionListResponse { versions: items }))
}

/// Create a version snapshot.
///
/// POST /dashboards/:id/versions
async fn create_version(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<CreateVersionRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let dashboard = service.get_dashboard(&id).await?;
    if dashboard.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let version = service
        .create_version(&id, request.message, &user.user_id)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(DashboardVersionResponse::from(version)),
    ))
}

/// Get a specific version.
///
/// GET /dashboards/:id/versions/:version
async fn get_version(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path((id, version)): Path<(String, i32)>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let dashboard = service.get_dashboard(&id).await?;
    if dashboard.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let v = service.get_version(&id, version).await?;

    Ok(Json(DashboardVersionResponse::from(v)))
}

/// Restore a dashboard to a previous version.
///
/// POST /dashboards/:id/restore
async fn restore_version(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<String>,
    Json(request): Json<RestoreVersionRequest>,
) -> ConsoleResult<impl IntoResponse> {
    let service = state.dashboard_service.clone();

    let existing = service.get_dashboard(&id).await?;
    if existing.workspace_id != workspace_id {
        return Err(ConsoleError::not_found("dashboard"));
    }

    let dashboard = service
        .restore_version(&id, request.version, &user.user_id)
        .await?;

    Ok(Json(DashboardResponse::from(dashboard)))
}
