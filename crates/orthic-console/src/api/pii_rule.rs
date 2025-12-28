//! PII rule API handlers.
//!
//! Provides endpoints for:
//! - GET /api/pii-rules - List all rules
//! - POST /api/pii-rules - Create custom rule
//! - GET /api/pii-rules/:id - Get single rule
//! - PUT /api/pii-rules/:id - Update rule
//! - DELETE /api/pii-rules/:id - Delete custom rule
//! - POST /api/pii-rules/reload - Trigger hot-reload

use crate::dto::pii_rule::{
    CreatePiiRuleRequest, ListPiiRulesParams, PiiRuleResponse, PiiRulesListResponse,
    ReloadResponse, UpdatePiiRuleRequest,
};
use crate::middleware::UserContext;
use crate::service::{CreatePiiRuleParams, ListPiiRulesQuery, PiiRuleService, UpdatePiiRuleParams};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::{get, post},
    Extension, Json, Router,
};
use std::sync::Arc;

/// Create PII rule routes.
pub fn pii_rule_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(list_pii_rules).post(create_pii_rule))
        .route("/reload", post(reload_pii_rules))
        .route(
            "/{id}",
            get(get_pii_rule)
                .put(update_pii_rule)
                .delete(delete_pii_rule),
        )
}

/// GET /api/pii-rules - List all PII rules.
async fn list_pii_rules(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<ListPiiRulesParams>,
) -> impl IntoResponse {
    let service = PiiRuleService::new(state.store.clone());

    let query = ListPiiRulesQuery {
        category: params.category,
        enabled_only: params.enabled_only,
    };

    match service.list_rules(query).await {
        Ok(result) => Json(PiiRulesListResponse::from(result)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/pii-rules - Create a new custom PII rule.
async fn create_pii_rule(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Json(req): Json<CreatePiiRuleRequest>,
) -> impl IntoResponse {
    let service = PiiRuleService::new(state.store.clone());

    let params = CreatePiiRuleParams {
        name: req.name,
        display_name: req.display_name,
        description: req.description,
        pattern: req.pattern,
        validator_name: req.validator_name,
        // Convert f64 to String for storage layer
        confidence: req.confidence.map(|c| c.to_string()),
        mask_mode: req.mask_mode,
        mask_pattern: req.mask_pattern,
        category: req.category,
        risk_level: req.risk_level,
        is_enabled: req.is_enabled,
        priority: req.priority,
    };

    match service.create_rule(params).await {
        Ok(rule) => (
            axum::http::StatusCode::CREATED,
            Json(PiiRuleResponse::from(rule)),
        )
            .into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/pii-rules/:id - Get a single PII rule.
async fn get_pii_rule(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(id): Path<i32>,
) -> impl IntoResponse {
    let service = PiiRuleService::new(state.store.clone());

    match service.get_rule(id).await {
        Ok(rule) => Json(PiiRuleResponse::from(rule)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// PUT /api/pii-rules/:id - Update a PII rule.
async fn update_pii_rule(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(id): Path<i32>,
    Json(req): Json<UpdatePiiRuleRequest>,
) -> impl IntoResponse {
    let service = PiiRuleService::new(state.store.clone());

    let params = UpdatePiiRuleParams {
        name: req.name,
        display_name: req.display_name,
        description: req.description,
        pattern: req.pattern,
        validator_name: req.validator_name,
        // Convert f64 to String for storage layer
        confidence: req.confidence.map(|c| c.to_string()),
        mask_mode: req.mask_mode,
        mask_pattern: req.mask_pattern,
        category: req.category,
        risk_level: req.risk_level,
        is_enabled: req.is_enabled,
        priority: req.priority,
    };

    match service.update_rule(id, params).await {
        Ok(rule) => Json(PiiRuleResponse::from(rule)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// DELETE /api/pii-rules/:id - Delete a custom PII rule.
async fn delete_pii_rule(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(id): Path<i32>,
) -> impl IntoResponse {
    let service = PiiRuleService::new(state.store.clone());

    match service.delete_rule(id).await {
        Ok(()) => axum::http::StatusCode::NO_CONTENT.into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/pii-rules/reload - Trigger hot-reload of PII rules.
async fn reload_pii_rules(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
) -> impl IntoResponse {
    let service = PiiRuleService::new(state.store.clone());

    match service.reload_rules().await {
        Ok(()) => Json(ReloadResponse {
            success: true,
            message: "PII rules reload triggered".to_string(),
        })
        .into_response(),
        Err(e) => e.into_response(),
    }
}
