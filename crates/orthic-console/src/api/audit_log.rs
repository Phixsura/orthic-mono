//! Audit log API handlers.
//!
//! Provides endpoints for:
//! - GET /api/admin/audit-logs - List audit logs with filtering
//! - GET /api/admin/audit-logs/:id - Get single audit log entry

use crate::dto::audit_log::{
    AuditLogPaginationResponse, AuditLogResponse, ListAuditLogsParams, ListAuditLogsResponse,
};
use crate::middleware::UserContext;
use crate::service::ListAuditLogsQuery;
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::get,
    Extension, Json, Router,
};
use std::sync::Arc;

/// Create audit log routes.
pub fn audit_log_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(list_audit_logs))
        .route("/{id}", get(get_audit_log))
}

/// GET /api/admin/audit-logs - List audit logs with filtering and pagination.
async fn list_audit_logs(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListAuditLogsParams>,
) -> impl IntoResponse {
    let org_id = match user.org_id.as_deref() {
        Some(id) => id.to_string(),
        None => return crate::error::ConsoleError::org_context_missing().into_response(),
    };
    let service = state.audit_log_service.clone();

    let query = ListAuditLogsQuery {
        actor_id: params.actor_id,
        action: params.action,
        resource_type: params.resource_type,
        resource_id: params.resource_id,
        status: params.status,
        start_time: params.start_time,
        end_time: params.end_time,
        limit: params.limit,
        offset: params.offset,
    };

    match service.list_audit_logs(&org_id, query).await {
        Ok(result) => {
            let has_more = result.offset + result.limit < result.total;
            let response = ListAuditLogsResponse {
                data: result
                    .items
                    .into_iter()
                    .map(AuditLogResponse::from)
                    .collect(),
                pagination: AuditLogPaginationResponse {
                    total: result.total,
                    limit: result.limit,
                    offset: result.offset,
                    has_more,
                },
            };
            Json(response).into_response()
        }
        Err(e) => e.into_response(),
    }
}

/// GET /api/admin/audit-logs/:id - Get single audit log.
async fn get_audit_log(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let org_id = match user.org_id.as_deref() {
        Some(id) => id.to_string(),
        None => return crate::error::ConsoleError::org_context_missing().into_response(),
    };
    let service = state.audit_log_service.clone();

    match service.get_audit_log(&org_id, id).await {
        Ok(log) => Json(AuditLogResponse::from(log)).into_response(),
        Err(e) => e.into_response(),
    }
}
