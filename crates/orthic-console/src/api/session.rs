//! Session API handlers.
//!
//! Provides endpoints for:
//! - POST /api/admin/sessions - Create a new session
//! - GET  /api/admin/sessions - List sessions
//! - GET  /api/admin/sessions/{id} - Get a session
//! - DELETE /api/admin/sessions/{id} - Delete (archive) a session
//! - GET  /api/admin/sessions/{id}/messages - Get session messages
//!
//! Note: These are API-only endpoints not currently used by the dashboard UI.
//! The dashboard uses the /chat-logs/sessions aggregation endpoints instead.

use crate::dto::chat_log::ChatLogResponse;
use crate::dto::session::{
    CreateSessionRequest, ListSessionsParams, SessionListResponse, SessionMessageResponse,
    SessionResponse,
};
use crate::error::ConsoleResult;
use crate::middleware::{FallbackWorkspaceId, StrictWorkspaceId, UserContext};
use crate::service::SessionMessages;
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::{delete, get, post},
    Extension, Json, Router,
};
use http::StatusCode;
use orthic_telemetry::info_;
use std::sync::Arc;

/// Create session routes.
pub fn session_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", post(create_session))
        .route("/", get(list_sessions))
        .route("/{id}", get(get_session))
        .route("/{id}", delete(delete_session))
        .route("/{id}/messages", get(get_session_messages))
}

/// POST /sessions - Create a new session.
async fn create_session(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(mut request): Json<CreateSessionRequest>,
) -> ConsoleResult<impl IntoResponse> {
    request.validate();
    let organization_id = user.org_id.unwrap_or(user.user_id);
    let session = state
        .session_service
        .create(&workspace_id, &organization_id, request)
        .await?;

    info_!(
        session_id = %session.id,
        workspace_id = %workspace_id,
        "session created"
    );

    Ok((StatusCode::CREATED, Json(session)))
}

/// GET /sessions - List sessions.
async fn list_sessions(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListSessionsParams>,
) -> ConsoleResult<Json<SessionListResponse>> {
    let result = state.session_service.list(&workspace_id, params).await?;
    Ok(Json(result))
}

/// GET /sessions/{id} - Get a single session.
async fn get_session(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<SessionResponse>> {
    let session = state.session_service.get(&workspace_id, &id).await?;
    Ok(Json(session))
}

/// DELETE /sessions/{id} - Soft-delete a session.
async fn delete_session(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<StatusCode> {
    state.session_service.delete(&workspace_id, &id).await?;

    info_!(
        session_id = %id,
        workspace_id = %workspace_id,
        "session deleted"
    );

    Ok(StatusCode::NO_CONTENT)
}

/// GET /sessions/{id}/messages - Get messages for a session.
///
/// Returns managed context messages or legacy chat logs depending on session type.
async fn get_session_messages(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<MessageQueryParams>,
) -> ConsoleResult<impl IntoResponse> {
    let result = state
        .session_service
        .get_messages(&workspace_id, &id, params.limit)
        .await?;

    match result {
        SessionMessages::Managed(msgs) => {
            let responses: Vec<SessionMessageResponse> =
                msgs.into_iter().map(SessionMessageResponse::from).collect();
            Ok(Json(serde_json::json!({
                "type": "managed",
                "data": responses,
            })))
        }
        SessionMessages::Legacy(logs) => {
            use crate::service::ChatLogInfo;
            let responses: Vec<ChatLogResponse> = logs
                .into_iter()
                .map(|log| ChatLogResponse::from(ChatLogInfo::from(log)))
                .collect();
            Ok(Json(serde_json::json!({
                "type": "legacy",
                "data": responses,
            })))
        }
    }
}

/// Query params for message listing.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct MessageQueryParams {
    pub limit: Option<i64>,
}
