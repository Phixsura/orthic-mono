//! Chat log API handlers.
//!
//! Provides endpoints for:
//! - GET /api/chat-logs - List chat logs with filtering
//! - GET /api/chat-logs/stats - Get aggregated statistics
//! - GET /api/chat-logs/:logid - Get single chat log by logid
//! - GET /api/chat-logs/logid/:logid - Get single chat log by logid (workspace-scoped)
//! - GET /api/chat-logs/routes/:route_id/logs - List logs for route (workspace-scoped)
//!
//! Note: The stats, logid/:logid, and routes/:route_id/logs sub-endpoints are API-only
//! and not currently used by the dashboard UI.

use crate::dto::chat_log::{
    ChatLogResponse, ChatLogStatsEntry, ChatLogsStatsResponse, ListChatLogsParams,
    ListChatLogsResponse, ListSessionsParams, ListSessionsResponse, PaginationResponse,
    PeriodResponse, SessionDetailResponse, SessionResponse,
};
use crate::middleware::{StrictWorkspaceId, UserContext};
use crate::service::{ChatLogStatsQuery, ListChatLogsQuery};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::get,
    Extension, Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;

/// Create chat log routes.
pub fn chat_log_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(list_chat_logs))
        .route("/stats", get(get_chat_logs_stats))
        .route("/sessions", get(list_sessions))
        .route("/sessions/{session_id}", get(get_session))
        .route("/logid/{logid}", get(get_chat_log_by_logid))
        .route("/routes/{route_id}/logs", get(list_logs_by_route))
        .route("/{logid}", get(get_chat_log))
}

/// GET /api/chat-logs - List chat logs with filtering and pagination.
async fn list_chat_logs(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListChatLogsParams>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();
    // Service expects organization_id for org-level scoping
    let org_id = user.org_id.unwrap_or_default();

    let query = ListChatLogsQuery {
        logid: params.logid,
        api_key_id: params.api_key_id,
        workspace_id: Some(workspace_id.clone()),
        route_id: params.route_id,
        model: params.model,
        provider: params.provider,
        status: params.status,
        risk_level: params.risk_level,
        start_time: params.start_time,
        end_time: params.end_time,
        min_tokens: params.min_tokens,
        max_tokens: params.max_tokens,
        limit: params.limit,
        offset: params.offset,
        order: params.order,
        trace_id: params.trace_id,
        session_id: params.session_id,
    };

    match service.list_chat_logs(&org_id, query).await {
        Ok(result) => {
            let has_more = result.offset + result.limit < result.total;
            let response = ListChatLogsResponse {
                data: result
                    .items
                    .into_iter()
                    .map(ChatLogResponse::from)
                    .collect(),
                pagination: PaginationResponse {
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

/// GET /api/chat-logs/stats - Get aggregated statistics.
async fn get_chat_logs_stats(
    StrictWorkspaceId(_workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<crate::dto::chat_log::ChatLogStatsParams>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();
    let org_id = user.org_id.unwrap_or_default();

    let now = Utc::now();
    let start_time = params
        .start_time
        .unwrap_or_else(|| now - chrono::Duration::days(7));
    let end_time = params.end_time.unwrap_or(now);

    let query = ChatLogStatsQuery {
        start_time: Some(start_time),
        end_time: Some(end_time),
        group_by: params.group_by,
    };

    match service.get_stats(&org_id, query).await {
        Ok(items) => {
            let response = ChatLogsStatsResponse {
                data: items.into_iter().map(ChatLogStatsEntry::from).collect(),
                period: PeriodResponse {
                    start: start_time,
                    end: end_time,
                },
            };
            Json(response).into_response()
        }
        Err(e) => e.into_response(),
    }
}

/// GET /api/chat-logs/:logid - Get single chat log.
async fn get_chat_log(
    StrictWorkspaceId(_workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(logid): Path<String>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();
    let org_id = user.org_id.unwrap_or_default();

    match service.get_chat_log(&org_id, &logid).await {
        Ok(log) => Json(ChatLogResponse::from(log)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/chat-logs/sessions - List sessions with pagination.
async fn list_sessions(
    StrictWorkspaceId(_workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListSessionsParams>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();
    let org_id = user.org_id.unwrap_or_default();
    match service
        .list_sessions(&org_id, params.limit, params.offset)
        .await
    {
        Ok(result) => {
            let has_more = result.offset + result.limit < result.total;
            let response = ListSessionsResponse {
                data: result
                    .items
                    .into_iter()
                    .map(SessionResponse::from)
                    .collect(),
                pagination: PaginationResponse {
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

/// GET /api/chat-logs/sessions/:session_id - Get session detail with all requests.
async fn get_session(
    StrictWorkspaceId(_workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(session_id): Path<String>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();
    let org_id = user.org_id.unwrap_or_default();

    match service.get_session(&org_id, &session_id).await {
        Ok(detail) => Json(SessionDetailResponse::from(detail)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/chat-logs/logid/:logid - Get single chat log by logid (workspace-scoped).
async fn get_chat_log_by_logid(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(logid): Path<String>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();

    match service
        .get_chat_log_by_logid_for_workspace(&logid, &workspace_id)
        .await
    {
        Ok(log) => Json(ChatLogResponse::from(log)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// Query parameters for listing logs by route.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RouteLogsQueryParams {
    /// Limit for pagination (default 20, max 100).
    pub limit: Option<i64>,
    /// Offset for pagination (default 0).
    pub offset: Option<i64>,
}

/// GET /api/chat-logs/routes/:route_id/logs - List logs for route (workspace-scoped).
/// Returns logs for the specified route within the workspace.
async fn list_logs_by_route(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(route_id): Path<String>,
    Query(params): Query<RouteLogsQueryParams>,
) -> impl IntoResponse {
    let service = state.chat_log_service.clone();

    match service
        .list_chat_logs_by_route_for_workspace(
            &route_id,
            &workspace_id,
            params.limit,
            params.offset,
        )
        .await
    {
        Ok(logs) => {
            let response: Vec<ChatLogResponse> =
                logs.into_iter().map(ChatLogResponse::from).collect();
            Json(response).into_response()
        }
        Err(e) => e.into_response(),
    }
}
