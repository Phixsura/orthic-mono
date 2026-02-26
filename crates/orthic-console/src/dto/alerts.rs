//! Alerts and budget management DTOs.
//!
//! Request and response types for alerts API endpoints:
//! - Budget status
//! - Alert rules (CRUD)
//! - Alert history

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================================
// Budget DTOs
// ============================================================================

/// Budget status response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct BudgetStatusResponse {
    /// Daily spending limit in microcents (null if no limit).
    pub daily_limit: Option<i64>,
    /// Daily amount used in microcents.
    pub daily_used: i64,
    /// Monthly spending limit in microcents (null if no limit).
    pub monthly_limit: Option<i64>,
    /// Monthly amount used in microcents.
    pub monthly_used: i64,
}

// ============================================================================
// Alert Rule DTOs
// ============================================================================

/// Alert rule response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct AlertRuleResponse {
    /// Rule ID.
    pub id: String,
    /// Rule name.
    pub name: String,
    /// Metric to monitor (e.g., "cost.daily", "errors.rate").
    pub metric: String,
    /// Condition operator (gt, lt, gte, lte).
    pub condition: String,
    /// Threshold value.
    pub threshold: f64,
    /// Evaluation period (e.g., "5m", "1h").
    pub period: String,
    /// Webhook URL for notifications (null if not configured).
    pub webhook_url: Option<String>,
    /// Notification channels.
    pub channels: Vec<String>,
    /// Whether the rule is enabled.
    pub enabled: bool,
    /// Last time this rule triggered (null if never).
    pub last_triggered_at: Option<DateTime<Utc>>,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
    /// Last updated timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Alert rules list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct AlertRuleListResponse {
    /// List of alert rules.
    pub items: Vec<AlertRuleResponse>,
    /// Total number of rules.
    pub total: i64,
    /// Current page number.
    pub page: i64,
    /// Items per page.
    pub per_page: i64,
    /// Total number of pages.
    pub total_pages: i64,
}

/// Query parameters for alert rules listing.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AlertRuleQueryParams {
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

/// Create alert rule request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateAlertRuleRequest {
    /// Rule name.
    pub name: String,
    /// Metric to monitor.
    pub metric: String,
    /// Condition operator (gt, lt, gte, lte).
    pub condition: String,
    /// Threshold value.
    pub threshold: f64,
    /// Evaluation period (e.g., "5m", "1h"). Defaults to "5m".
    pub period: Option<String>,
    /// Notification channels (e.g., ["webhook", "slack"]).
    pub channels: Option<Vec<String>>,
    /// Webhook URL for notifications.
    pub webhook_url: Option<String>,
}

/// Update alert rule request.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateAlertRuleRequest {
    /// Rule name.
    pub name: Option<String>,
    /// Metric to monitor.
    pub metric: Option<String>,
    /// Condition operator.
    pub condition: Option<String>,
    /// Threshold value.
    pub threshold: Option<f64>,
    /// Evaluation period (e.g., "5m", "1h").
    pub period: Option<String>,
    /// Notification channels.
    pub channels: Option<Vec<String>>,
    /// Webhook URL.
    pub webhook_url: Option<String>,
    /// Whether the rule is enabled.
    pub enabled: Option<bool>,
}

// ============================================================================
// Alert History DTOs
// ============================================================================

/// Alert history entry response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct AlertHistoryResponse {
    /// Entry ID.
    pub id: String,
    /// Rule ID that triggered.
    pub rule_id: String,
    /// Rule name at time of trigger.
    pub rule_name: String,
    /// Metric that triggered the alert.
    pub metric: String,
    /// Actual value that crossed the threshold.
    pub value: f64,
    /// Threshold that was crossed.
    pub threshold: f64,
    /// Alert status (triggered, resolved, acknowledged).
    pub status: String,
    /// When the alert was triggered.
    pub triggered_at: DateTime<Utc>,
    /// When the alert was resolved (null if not yet resolved).
    pub resolved_at: Option<DateTime<Utc>>,
}

/// Alert history list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct AlertHistoryListResponse {
    /// List of alert history entries.
    pub items: Vec<AlertHistoryResponse>,
    /// Total number of history entries.
    pub total: i64,
    /// Current page number.
    pub page: i64,
    /// Items per page.
    pub per_page: i64,
    /// Total number of pages.
    pub total_pages: i64,
}

/// Query parameters for alert history.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AlertHistoryQueryParams {
    /// Filter by status.
    pub status: Option<String>,
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_budget_status_response_serialize() {
        let resp = BudgetStatusResponse {
            daily_limit: Some(100_000_000),
            daily_used: 25_000_000,
            monthly_limit: Some(2_000_000_000),
            monthly_used: 500_000_000,
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"daily_limit\""));
        assert!(json.contains("\"daily_used\""));
        assert!(json.contains("\"monthly_limit\""));
        assert!(json.contains("\"monthly_used\""));
    }

    #[test]
    fn test_create_alert_rule_request_deserialize() {
        let json =
            r#"{"name":"High cost","metric":"cost.daily","condition":"gt","threshold":100.0}"#;
        let req: CreateAlertRuleRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.name, "High cost");
        assert_eq!(req.metric, "cost.daily");
        assert_eq!(req.condition, "gt");
        assert_eq!(req.threshold, 100.0);
        assert!(req.webhook_url.is_none());
    }

    #[test]
    fn test_update_alert_rule_request_deserialize() {
        let json = r#"{"enabled": false}"#;
        let req: UpdateAlertRuleRequest = serde_json::from_str(json).unwrap();
        assert!(req.name.is_none());
        assert_eq!(req.enabled, Some(false));
    }

    #[test]
    fn test_alert_history_query_params_deserialize() {
        let json = r#"{"status":"triggered","page":1,"per_page":20}"#;
        let params: AlertHistoryQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.status, Some("triggered".to_string()));
        assert_eq!(params.page, Some(1));
        assert_eq!(params.per_page, Some(20));
    }
}
