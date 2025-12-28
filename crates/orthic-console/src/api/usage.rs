//! Usage statistics API handlers.
//!
//! REST API endpoints for querying usage statistics:
//! - GET /api/usage - Usage overview
//! - GET /api/usage/by-endpoint - Usage by endpoint
//! - GET /api/usage/by-key - Usage by API key
//! - GET /api/usage/by-model - Usage by model
//! - GET /api/usage/timeseries - Time-series data
//! - GET /api/usage/realtime - Real-time usage

use axum::{
    extract::{Query, State},
    routing::get,
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    ApiKeyUsageListResponse, EndpointUsageListResponse, ModelUsageListResponse,
    ModelUsageResponse, RealtimeQueryParams, TimeSeriesQueryParams, TimeSeriesResponse,
    UsageDataPointResponse, UsageOverviewResponse, UsageQueryParams,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::{UsageQuery, UsageService};
use crate::state::AppState;

/// Create usage routes.
pub fn usage_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/usage", get(get_overview))
        .route("/api/usage/by-endpoint", get(get_by_endpoint))
        .route("/api/usage/by-key", get(get_by_api_key))
        .route("/api/usage/by-model", get(get_by_model))
        .route("/api/usage/timeseries", get(get_time_series))
        .route("/api/usage/realtime", get(get_realtime))
}

/// Convert query params to service query.
fn to_usage_query(params: &UsageQueryParams) -> UsageQuery {
    UsageQuery {
        start_date: params.start_date,
        end_date: params.end_date,
        endpoint_id: params.endpoint_id.clone(),
        api_key_id: params.api_key_id.clone(),
        model: params.model.clone(),
        page: params.page,
        per_page: params.per_page,
    }
}

/// GET /api/usage
///
/// Get usage overview statistics.
async fn get_overview(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<UsageQueryParams>,
) -> ConsoleResult<Json<UsageOverviewResponse>> {
    let service = UsageService::new(state.store.clone());
    let query = to_usage_query(&params);

    let overview = service.get_overview(&user.user_id, &query).await?;

    Ok(Json(UsageOverviewResponse::from(overview)))
}

/// GET /api/usage/by-endpoint
///
/// Get usage statistics grouped by endpoint.
async fn get_by_endpoint(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<UsageQueryParams>,
) -> ConsoleResult<Json<EndpointUsageListResponse>> {
    let service = UsageService::new(state.store.clone());
    let query = to_usage_query(&params);

    let result = service.get_by_endpoint(&user.user_id, &query).await?;

    Ok(Json(EndpointUsageListResponse::from(result)))
}

/// GET /api/usage/by-key
///
/// Get usage statistics grouped by API key.
async fn get_by_api_key(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<UsageQueryParams>,
) -> ConsoleResult<Json<ApiKeyUsageListResponse>> {
    let service = UsageService::new(state.store.clone());
    let query = to_usage_query(&params);

    let result = service.get_by_api_key(&user.user_id, &query).await?;

    Ok(Json(ApiKeyUsageListResponse::from(result)))
}

/// GET /api/usage/by-model
///
/// Get usage statistics grouped by model.
async fn get_by_model(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<UsageQueryParams>,
) -> ConsoleResult<Json<ModelUsageListResponse>> {
    let service = UsageService::new(state.store.clone());
    let query = to_usage_query(&params);

    let items = service.get_by_model(&user.user_id, &query).await?;

    Ok(Json(ModelUsageListResponse {
        items: items.into_iter().map(ModelUsageResponse::from).collect(),
    }))
}

/// GET /api/usage/timeseries
///
/// Get time-series usage data.
async fn get_time_series(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<TimeSeriesQueryParams>,
) -> ConsoleResult<Json<TimeSeriesResponse>> {
    let service = UsageService::new(state.store.clone());

    let query = UsageQuery {
        start_date: params.start_date,
        end_date: params.end_date,
        endpoint_id: params.endpoint_id.clone(),
        api_key_id: params.api_key_id.clone(),
        model: params.model.clone(),
        page: None,
        per_page: None,
    };

    let data = service
        .get_time_series(&user.user_id, &query, &params.bucket_size)
        .await?;

    Ok(Json(TimeSeriesResponse {
        data: data.into_iter().map(UsageDataPointResponse::from).collect(),
        bucket_size: params.bucket_size,
    }))
}

/// GET /api/usage/realtime
///
/// Get real-time usage for the current period.
async fn get_realtime(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<RealtimeQueryParams>,
) -> ConsoleResult<Json<UsageOverviewResponse>> {
    let service = UsageService::new(state.store.clone());

    let overview = service.get_realtime(&user.user_id, &params.period).await?;

    Ok(Json(UsageOverviewResponse::from(overview)))
}
