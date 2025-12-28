//! Chat log API handlers.
//!
//! Provides endpoints for:
//! - GET /api/chat-logs - List chat logs with filtering
//! - GET /api/chat-logs/stats - Get aggregated statistics
//! - GET /api/chat-logs/:request_id - Get single chat log

use crate::dto::chat_log::{
    ChatLogResponse, ChatLogStatsEntry, ChatLogsStatsResponse, ListChatLogsParams,
    ListChatLogsResponse, PaginationResponse, PeriodResponse,
};
use crate::middleware::UserContext;
use crate::service::{ChatLogService, ChatLogStatsQuery, ListChatLogsQuery};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::get,
    Extension, Json, Router,
};
use chrono::Utc;
use std::sync::Arc;

/// Create chat log routes.
pub fn chat_log_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(list_chat_logs))
        .route("/stats", get(get_chat_logs_stats))
        .route("/{request_id}", get(get_chat_log))
}

/// GET /api/chat-logs - List chat logs with filtering and pagination.
async fn list_chat_logs(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListChatLogsParams>,
) -> impl IntoResponse {
    let service = ChatLogService::new(state.store.clone());

    let query = ListChatLogsQuery {
        api_key_id: params.api_key_id,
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
    };

    match service.list_chat_logs(&user.user_id, query).await {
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
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<crate::dto::chat_log::ChatLogStatsParams>,
) -> impl IntoResponse {
    let service = ChatLogService::new(state.store.clone());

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

    match service.get_stats(&user.user_id, query).await {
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

/// GET /api/chat-logs/:request_id - Get single chat log.
async fn get_chat_log(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(request_id): Path<String>,
) -> impl IntoResponse {
    let service = ChatLogService::new(state.store.clone());

    match service.get_chat_log(&user.user_id, &request_id).await {
        Ok(log) => Json(ChatLogResponse::from(log)).into_response(),
        Err(e) => e.into_response(),
    }
}
