//! Feedback API handlers.
//!
//! Provides endpoints for user feedback on LLM responses (Helicone-style):
//! - POST /api/feedback - Submit feedback for a request
//! - GET /api/feedback - List feedback with filters
//! - GET /api/feedback/:request_id - Get feedback for a specific request
//! - DELETE /api/feedback/:request_id - Delete feedback
//! - GET /api/feedback/stats - Get feedback statistics

use crate::dto::feedback::{
    FeedbackListResponse, FeedbackResponse, FeedbackStatsParams, FeedbackSummaryResponse,
    ListFeedbackParams, SubmitFeedbackRequest,
};
use crate::error::ConsoleError;
use crate::middleware::UserContext;
use crate::service::{FeedbackService, FeedbackStatsQuery, ListFeedbackQuery, SubmitFeedbackParams};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::{get, post},
    Extension, Json, Router,
};
use std::sync::Arc;

/// Create feedback routes.
pub fn feedback_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", post(submit_feedback).get(list_feedback))
        .route("/stats", get(get_feedback_stats))
        .route(
            "/{request_id}",
            get(get_feedback).delete(delete_feedback),
        )
}

/// Helper to get workspace_id from user context.
fn get_workspace_id(user: &UserContext) -> Result<&str, ConsoleError> {
    user.workspace_id
        .as_deref()
        .ok_or_else(ConsoleError::workspace_context_missing)
}

/// POST /api/feedback - Submit feedback for a request.
///
/// Helicone-compatible endpoint for submitting user feedback.
/// Feedback can be positive (rating=1) or negative (rating=-1).
async fn submit_feedback(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<SubmitFeedbackRequest>,
) -> impl IntoResponse {
    let workspace_id = match get_workspace_id(&user) {
        Ok(ws) => ws,
        Err(e) => return e.into_response(),
    };

    let service = FeedbackService::new(state.store.clone());

    let params = SubmitFeedbackParams {
        logid: req.request_id,
        rating: req.rating,
        comment: req.comment,
        tags: req.tags,
        feedback_source: Some("api".to_string()),
        user_id: Some(user.user_id.clone()),
    };

    match service
        .submit_feedback(workspace_id, user.org_id.as_deref(), params)
        .await
    {
        Ok(feedback) => (
            axum::http::StatusCode::CREATED,
            Json(FeedbackResponse::from(feedback)),
        )
            .into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/feedback - List feedback with optional filters.
async fn list_feedback(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListFeedbackParams>,
) -> impl IntoResponse {
    let workspace_id = match get_workspace_id(&user) {
        Ok(ws) => ws,
        Err(e) => return e.into_response(),
    };

    let service = FeedbackService::new(state.store.clone());

    let query = ListFeedbackQuery {
        rating: params.rating,
        model: params.model,
        route_id: params.route_id,
        provider_id: params.provider_id,
        start_time: params.start_time,
        end_time: params.end_time,
        page: params.page,
        per_page: params.per_page,
    };

    match service.list_feedback(workspace_id, query).await {
        Ok(result) => Json(FeedbackListResponse::from(result)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/feedback/:request_id - Get feedback for a specific request.
async fn get_feedback(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(request_id): Path<String>,
) -> impl IntoResponse {
    let workspace_id = match get_workspace_id(&user) {
        Ok(ws) => ws,
        Err(e) => return e.into_response(),
    };

    let service = FeedbackService::new(state.store.clone());

    match service.get_feedback(&request_id, workspace_id).await {
        Ok(Some(feedback)) => Json(FeedbackResponse::from(feedback)).into_response(),
        Ok(None) => axum::http::StatusCode::NOT_FOUND.into_response(),
        Err(e) => e.into_response(),
    }
}

/// DELETE /api/feedback/:request_id - Delete feedback for a request.
async fn delete_feedback(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(request_id): Path<String>,
) -> impl IntoResponse {
    let workspace_id = match get_workspace_id(&user) {
        Ok(ws) => ws,
        Err(e) => return e.into_response(),
    };

    let service = FeedbackService::new(state.store.clone());

    match service
        .delete_feedback(&request_id, workspace_id, &user.user_id)
        .await
    {
        Ok(true) => axum::http::StatusCode::NO_CONTENT.into_response(),
        Ok(false) => axum::http::StatusCode::NOT_FOUND.into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/feedback/stats - Get feedback statistics.
async fn get_feedback_stats(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<FeedbackStatsParams>,
) -> impl IntoResponse {
    let workspace_id = match get_workspace_id(&user) {
        Ok(ws) => ws,
        Err(e) => return e.into_response(),
    };

    let service = FeedbackService::new(state.store.clone());

    let query = FeedbackStatsQuery {
        start_time: params.start_time,
        end_time: params.end_time,
        group_by: params.group_by,
    };

    match service.get_stats(workspace_id, query).await {
        Ok(stats) => Json(FeedbackSummaryResponse::from(stats)).into_response(),
        Err(e) => e.into_response(),
    }
}
