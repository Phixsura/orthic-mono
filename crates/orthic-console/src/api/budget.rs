//! Budget overview API handler.
//!
//! REST API endpoint:
//! - GET /budget/overview - Aggregated budget and quota view

use axum::{extract::State, routing::get, Json, Router};
use std::sync::Arc;

use crate::dto::budget::{ApiKeyQuotaSummary, BudgetOverviewResponse, RouteBudgetSummary};
use crate::error::ConsoleResult;
use crate::middleware::StrictWorkspaceId;
use crate::state::AppState;

/// Create budget routes.
pub fn budget_routes() -> Router<Arc<AppState>> {
    Router::new().route("/budget/overview", get(get_budget_overview))
}

/// GET /budget/overview
///
/// Aggregated view of workspace budgets, API key quotas, and route configs.
async fn get_budget_overview(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<Json<BudgetOverviewResponse>> {
    // Fetch budget status and balance in parallel
    let billing = state.billing_service.clone();
    let store = state.store.clone();

    let (budget_status, balance, api_keys, routes) = tokio::try_join!(
        billing.get_budget_status(&workspace_id),
        billing.get_balance(&workspace_id),
        async { Ok::<_, crate::error::ConsoleError>(store.list_api_keys(&workspace_id).await?) },
        async { Ok::<_, crate::error::ConsoleError>(store.list_routes(&workspace_id).await?) },
    )?;

    let api_key_summaries: Vec<ApiKeyQuotaSummary> = api_keys
        .into_iter()
        .map(|k| {
            let has_limits = k.rpm_limit.is_some()
                || k.tpm_limit.is_some()
                || k.rpd_limit.is_some()
                || k.tpd_limit.is_some();
            ApiKeyQuotaSummary {
                id: k.id,
                name: k.name.unwrap_or_default(),
                enabled: k.enabled,
                rpm_limit: k.rpm_limit,
                tpm_limit: k.tpm_limit,
                rpd_limit: k.rpd_limit,
                tpd_limit: k.tpd_limit,
                has_limits,
            }
        })
        .collect();

    let route_summaries: Vec<RouteBudgetSummary> = routes
        .into_iter()
        .map(|r| RouteBudgetSummary {
            id: r.id,
            name: r.name,
            enabled: r.enabled,
            // Route-level budgets require parsing YAML config from orthic-route-protocol.
            // The console doesn't depend on that crate, so we report workspace-level
            // budgets above and leave per-route fields as None for now.
            daily_budget_usd: None,
            monthly_budget_usd: None,
            rpm_limit: None,
            tpm_limit: None,
            budget_action: None,
            has_budget: false,
        })
        .collect();

    let response = BudgetOverviewResponse::build(
        budget_status.daily_limit,
        budget_status.daily_used,
        budget_status.monthly_limit,
        budget_status.monthly_used,
        balance,
        api_key_summaries,
        route_summaries,
    );

    Ok(Json(response))
}
