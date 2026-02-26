//! Alerts and budget management API handlers.
//!
//! REST API endpoints for alert and budget operations:
//! - GET /billing/budget - Get budget status
//! - GET /alerts/rules - List alert rules
//! - POST /alerts/rules - Create alert rule
//! - PATCH /alerts/rules/:id - Update alert rule
//! - DELETE /alerts/rules/:id - Delete alert rule
//! - GET /alerts/history - List alert history

use axum::{
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use orthic_storage::AlertRuleChangeset;
use std::sync::Arc;

use crate::dto::alerts::{
    AlertHistoryListResponse, AlertHistoryQueryParams, AlertHistoryResponse, AlertRuleListResponse,
    AlertRuleQueryParams, AlertRuleResponse, BudgetStatusResponse, CreateAlertRuleRequest,
    UpdateAlertRuleRequest,
};
use crate::error::ConsoleResult;
use crate::middleware::{FallbackWorkspaceId, UserContext};
use crate::state::AppState;

/// Create alert and budget routes.
pub fn alerts_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Budget endpoint
        .route("/billing/budget", get(get_budget_status))
        // Alert rules endpoints
        .route("/alerts/rules", get(list_alert_rules))
        .route("/alerts/rules", post(create_alert_rule))
        .route("/alerts/rules/{id}", patch(update_alert_rule))
        .route("/alerts/rules/{id}", delete(delete_alert_rule))
        // Alert history endpoint
        .route("/alerts/history", get(list_alert_history))
}

/// GET /billing/budget
///
/// Get budget status for the current workspace.
/// Returns daily and monthly spending limits and current usage.
async fn get_budget_status(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<Json<BudgetStatusResponse>> {
    let status = state
        .billing_service
        .get_budget_status(&workspace_id)
        .await?;

    let response = BudgetStatusResponse {
        daily_limit: status.daily_limit,
        daily_used: status.daily_used,
        monthly_limit: status.monthly_limit,
        monthly_used: status.monthly_used,
    };

    Ok(Json(response))
}

/// GET /alerts/rules
///
/// List alert rules for the current workspace with pagination.
async fn list_alert_rules(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<AlertRuleQueryParams>,
) -> ConsoleResult<Json<AlertRuleListResponse>> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(20).clamp(1, 100);

    let (rules, total) = state
        .alert_service
        .list_rules(&workspace_id, page, per_page)
        .await?;

    let total_pages = if per_page > 0 {
        (total + per_page - 1) / per_page
    } else {
        0
    };

    let items = rules
        .into_iter()
        .map(|r| AlertRuleResponse {
            id: r.id,
            name: r.name,
            metric: r.metric,
            condition: r.condition,
            threshold: r.threshold,
            period: r.period,
            webhook_url: r.webhook_url,
            channels: r.channels,
            enabled: r.enabled,
            last_triggered_at: r.last_triggered_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect();

    Ok(Json(AlertRuleListResponse {
        items,
        total,
        page,
        per_page,
        total_pages,
    }))
}

/// POST /alerts/rules
///
/// Create a new alert rule.
async fn create_alert_rule(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<CreateAlertRuleRequest>,
) -> ConsoleResult<Json<AlertRuleResponse>> {
    let org_id = user.org_id.as_deref().unwrap_or(&workspace_id);

    let rule = state
        .alert_service
        .create_rule(
            &workspace_id,
            org_id,
            &req.name,
            &req.metric,
            &req.condition,
            req.threshold,
            req.period.as_deref(),
            req.channels.as_deref(),
            req.webhook_url.as_deref(),
        )
        .await?;

    let response = AlertRuleResponse {
        id: rule.id,
        name: rule.name,
        metric: rule.metric,
        condition: rule.condition,
        threshold: rule.threshold,
        period: rule.period,
        webhook_url: rule.webhook_url,
        channels: rule.channels,
        enabled: rule.enabled,
        last_triggered_at: rule.last_triggered_at,
        created_at: rule.created_at,
        updated_at: rule.updated_at,
    };

    Ok(Json(response))
}

/// PATCH /alerts/rules/:id
///
/// Update an existing alert rule.
async fn update_alert_rule(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdateAlertRuleRequest>,
) -> ConsoleResult<Json<AlertRuleResponse>> {
    let mut changeset = AlertRuleChangeset::new();
    if let Some(n) = req.name {
        changeset = changeset.name(n);
    }
    if let Some(m) = req.metric {
        changeset = changeset.metric(m);
    }
    if let Some(c) = req.condition {
        changeset = changeset.condition(c);
    }
    if let Some(t) = req.threshold {
        changeset = changeset.threshold(t);
    }
    if let Some(p) = req.period {
        changeset = changeset.period(p);
    }
    if let Some(c) = req.channels {
        changeset = changeset.channels(c);
    }
    if req.webhook_url.is_some() {
        changeset = changeset.webhook_url(req.webhook_url);
    }
    if let Some(e) = req.enabled {
        changeset = changeset.enabled(e);
    }

    let rule = state
        .alert_service
        .update_rule(&workspace_id, &id, changeset)
        .await?;

    let response = AlertRuleResponse {
        id: rule.id,
        name: rule.name,
        metric: rule.metric,
        condition: rule.condition,
        threshold: rule.threshold,
        period: rule.period,
        webhook_url: rule.webhook_url,
        channels: rule.channels,
        enabled: rule.enabled,
        last_triggered_at: rule.last_triggered_at,
        created_at: rule.created_at,
        updated_at: rule.updated_at,
    };

    Ok(Json(response))
}

/// DELETE /alerts/rules/:id
///
/// Delete an alert rule.
async fn delete_alert_rule(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<()> {
    state.alert_service.delete_rule(&workspace_id, &id).await?;

    Ok(())
}

/// GET /alerts/history
///
/// List alert history entries for the current workspace.
async fn list_alert_history(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<AlertHistoryQueryParams>,
) -> ConsoleResult<Json<AlertHistoryListResponse>> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(20).clamp(1, 100);

    let (entries, total) = state
        .alert_service
        .list_history(&workspace_id, params.status.as_deref(), page, per_page)
        .await?;

    let total_pages = if per_page > 0 {
        (total + per_page - 1) / per_page
    } else {
        0
    };

    let items = entries
        .into_iter()
        .map(|e| AlertHistoryResponse {
            id: e.id,
            rule_id: e.rule_id,
            rule_name: e.rule_name,
            metric: e.metric,
            value: e.value,
            threshold: e.threshold,
            status: e.status,
            triggered_at: e.triggered_at,
            resolved_at: e.resolved_at,
        })
        .collect();

    Ok(Json(AlertHistoryListResponse {
        items,
        total,
        page,
        per_page,
        total_pages,
    }))
}
