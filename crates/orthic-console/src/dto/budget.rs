//! Budget management DTOs.
//!
//! Response types for the budget overview API endpoint.

use serde::Serialize;

// ============================================================================
// Budget Overview
// ============================================================================

/// Budget overview response aggregating workspace spending and quota limits.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct BudgetOverviewResponse {
    /// Daily spending limit in microcents (None if unlimited).
    pub daily_limit: Option<i64>,
    /// Daily spending limit formatted as currency string.
    pub daily_limit_formatted: Option<String>,
    /// Amount spent today in microcents.
    pub daily_used: i64,
    /// Daily used formatted as currency string.
    pub daily_used_formatted: String,
    /// Daily utilization percentage (0-100). None if no limit.
    pub daily_utilization_pct: Option<f64>,

    /// Monthly spending limit in microcents (None if unlimited).
    pub monthly_limit: Option<i64>,
    /// Monthly spending limit formatted as currency string.
    pub monthly_limit_formatted: Option<String>,
    /// Amount spent this month in microcents.
    pub monthly_used: i64,
    /// Monthly used formatted as currency string.
    pub monthly_used_formatted: String,
    /// Monthly utilization percentage (0-100). None if no limit.
    pub monthly_utilization_pct: Option<f64>,

    /// Credit account balance in microcents.
    pub balance: i64,
    /// Balance formatted as currency string.
    pub balance_formatted: String,

    /// API key quota summaries.
    pub api_keys: Vec<ApiKeyQuotaSummary>,
    /// Route budget summaries.
    pub routes: Vec<RouteBudgetSummary>,
}

/// Per-API-key quota summary.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ApiKeyQuotaSummary {
    /// API key ID.
    pub id: String,
    /// API key name/description.
    pub name: String,
    /// Whether the key is enabled.
    pub enabled: bool,
    /// Requests per minute limit (None if unlimited).
    pub rpm_limit: Option<i32>,
    /// Tokens per minute limit (None if unlimited).
    pub tpm_limit: Option<i32>,
    /// Requests per day limit (None if unlimited).
    pub rpd_limit: Option<i32>,
    /// Tokens per day limit (None if unlimited).
    pub tpd_limit: Option<i64>,
    /// Whether any quota limit is configured.
    pub has_limits: bool,
}

/// Per-route budget summary.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteBudgetSummary {
    /// Route ID.
    pub id: String,
    /// Route name.
    pub name: String,
    /// Whether the route is enabled.
    pub enabled: bool,
    /// Daily USD budget (None if unlimited).
    pub daily_budget_usd: Option<f64>,
    /// Monthly USD budget (None if unlimited).
    pub monthly_budget_usd: Option<f64>,
    /// RPM limit from quota config (None if unlimited).
    pub rpm_limit: Option<i32>,
    /// TPM limit from quota config (None if unlimited).
    pub tpm_limit: Option<i32>,
    /// Budget action when limit is exceeded.
    pub budget_action: Option<String>,
    /// Whether any budget/quota is configured.
    pub has_budget: bool,
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Format microcents as a currency string.
fn format_microcents(microcents: i64) -> String {
    let dollars = microcents as f64 / 100_000_000.0;
    if microcents < 0 {
        format!("-${:.2}", dollars.abs())
    } else {
        format!("${:.2}", dollars)
    }
}

/// Calculate utilization percentage, None if limit is None or zero.
fn utilization_pct(used: i64, limit: Option<i64>) -> Option<f64> {
    limit.and_then(|l| {
        if l > 0 {
            Some((used as f64 / l as f64) * 100.0)
        } else {
            None
        }
    })
}

impl BudgetOverviewResponse {
    /// Build from budget status, balance, API keys, and routes.
    pub fn build(
        daily_limit: Option<i64>,
        daily_used: i64,
        monthly_limit: Option<i64>,
        monthly_used: i64,
        balance: i64,
        api_keys: Vec<ApiKeyQuotaSummary>,
        routes: Vec<RouteBudgetSummary>,
    ) -> Self {
        Self {
            daily_limit,
            daily_limit_formatted: daily_limit.map(format_microcents),
            daily_used,
            daily_used_formatted: format_microcents(daily_used),
            daily_utilization_pct: utilization_pct(daily_used, daily_limit),
            monthly_limit,
            monthly_limit_formatted: monthly_limit.map(format_microcents),
            monthly_used,
            monthly_used_formatted: format_microcents(monthly_used),
            monthly_utilization_pct: utilization_pct(monthly_used, monthly_limit),
            balance,
            balance_formatted: format_microcents(balance),
            api_keys,
            routes,
        }
    }
}
