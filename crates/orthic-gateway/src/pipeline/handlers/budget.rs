//! Budget checking and tracking handler.
//!
//! Enforces daily and monthly budget limits configured in RouteConfig.
//! Uses Redis for fast budget tracking with automatic TTL-based expiration.
//!
//! # Timezone Support
//!
//! Budget buckets are computed based on the configured region timezone.
//! This ensures budget resets at midnight in the user's local time.

use crate::alert::{AlertEvent, AlertNotifier, AlertSeverity};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use chrono::Utc;
use chrono_tz::Tz;
use orthic_common::{redis_keys, ErrorCode};
use orthic_route_protocol::BudgetAction;
use orthic_telemetry::{debug_, warn_};
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use std::sync::Arc;
use std::time::Duration;

/// Budget check status.
#[derive(Debug, Clone)]
pub struct BudgetStatus {
    pub daily_used_micro_cents: i64,
    pub daily_limit_micro_cents: Option<i64>,
    pub monthly_used_micro_cents: i64,
    pub monthly_limit_micro_cents: Option<i64>,
    pub daily_exceeded: bool,
    pub monthly_exceeded: bool,
    pub alert_triggered: bool,
}

/// Handler for budget checking (before forward).
///
/// Checks workspace-level daily/monthly budget limits from RouteConfig.
/// Action can be `Block` (reject with 429), `Alert` (log only, continue),
/// or `Degrade` (switch to a cheaper model).
pub struct BudgetHandler {
    redis: ConnectionManager,
    /// Region timezone for bucket calculation.
    timezone: Tz,
    /// Optional alert notifier for sending budget notifications.
    alert_notifier: Option<Arc<AlertNotifier>>,
}

impl BudgetHandler {
    /// Create a new budget handler with UTC timezone.
    pub fn new(redis: ConnectionManager) -> Self {
        Self {
            redis,
            timezone: Tz::UTC,
            alert_notifier: None,
        }
    }

    /// Create a new budget handler with a specific timezone.
    pub fn with_timezone(redis: ConnectionManager, timezone: &str) -> Self {
        let tz = timezone.parse().unwrap_or(Tz::UTC);
        Self {
            redis,
            timezone: tz,
            alert_notifier: None,
        }
    }

    /// Create a new budget handler with an alert notifier.
    pub fn with_alert_notifier(redis: ConnectionManager, notifier: Arc<AlertNotifier>) -> Self {
        Self {
            redis,
            timezone: Tz::UTC,
            alert_notifier: Some(notifier),
        }
    }

    /// Get the current time in the configured timezone.
    fn now_in_timezone(&self) -> chrono::DateTime<Tz> {
        Utc::now().with_timezone(&self.timezone)
    }

    /// Check current budget status without modifying counters.
    async fn check_budget(
        &self,
        workspace_id: &str,
        daily_usd: Option<f64>,
        monthly_usd: Option<f64>,
        alert_threshold: f64,
    ) -> Result<BudgetStatus, OrthicError> {
        let now = self.now_in_timezone();
        let day_bucket = now.format("%Y%m%d").to_string();
        let month_bucket = now.format("%Y%m").to_string();

        let mut conn = self.redis.clone();

        // Get current usage (micro_cents)
        let daily_key = redis_keys::budget::daily(workspace_id, &day_bucket);
        let monthly_key = redis_keys::budget::monthly(workspace_id, &month_bucket);

        let daily_used: i64 = match conn.get(&daily_key).await {
            Ok(v) => v,
            Err(e) => {
                warn_!(
                    workspace_id = %workspace_id,
                    key = %daily_key,
                    error = %e,
                    "Redis GET failed for daily budget, defaulting to 0"
                );
                0
            }
        };
        let monthly_used: i64 = match conn.get(&monthly_key).await {
            Ok(v) => v,
            Err(e) => {
                warn_!(
                    workspace_id = %workspace_id,
                    key = %monthly_key,
                    error = %e,
                    "Redis GET failed for monthly budget, defaulting to 0"
                );
                0
            }
        };

        // Convert USD to micro_cents for comparison (1 USD = 1,000,000 micro_cents)
        // Use round() to avoid floating point precision issues (e.g., 0.1 * 1e6 = 99999.99...)
        let daily_limit = daily_usd.map(|usd| (usd * 1_000_000.0).round() as i64);
        let monthly_limit = monthly_usd.map(|usd| (usd * 1_000_000.0).round() as i64);

        // Check exceeded
        let daily_exceeded = daily_limit.map(|l| daily_used >= l).unwrap_or(false);
        let monthly_exceeded = monthly_limit.map(|l| monthly_used >= l).unwrap_or(false);

        // Check alert threshold
        let daily_alert = daily_limit
            .map(|l| daily_used as f64 >= l as f64 * alert_threshold)
            .unwrap_or(false);
        let monthly_alert = monthly_limit
            .map(|l| monthly_used as f64 >= l as f64 * alert_threshold)
            .unwrap_or(false);
        let alert_triggered = daily_alert || monthly_alert;

        Ok(BudgetStatus {
            daily_used_micro_cents: daily_used,
            daily_limit_micro_cents: daily_limit,
            monthly_used_micro_cents: monthly_used,
            monthly_limit_micro_cents: monthly_limit,
            daily_exceeded,
            monthly_exceeded,
            alert_triggered,
        })
    }

    /// Record spend after billing completes.
    ///
    /// Call this from BillingHandler after successful billing to track budget usage.
    pub async fn record_spend(
        &self,
        workspace_id: &str,
        cost_micro_cents: i64,
    ) -> Result<(), OrthicError> {
        if cost_micro_cents <= 0 {
            return Ok(());
        }

        let now = self.now_in_timezone();
        let day_bucket = now.format("%Y%m%d").to_string();
        let month_bucket = now.format("%Y%m").to_string();

        let mut conn = self.redis.clone();

        let daily_key = redis_keys::budget::daily(workspace_id, &day_bucket);
        let monthly_key = redis_keys::budget::monthly(workspace_id, &month_bucket);

        // Increment daily; only set TTL when key is first created
        let daily_val: i64 = conn
            .incr(&daily_key, cost_micro_cents)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        if daily_val == cost_micro_cents {
            let _: () = conn
                .expire(&daily_key, 90000) // 25 hours
                .await
                .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        }

        // Increment monthly; only set TTL when key is first created
        let monthly_val: i64 = conn
            .incr(&monthly_key, cost_micro_cents)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        if monthly_val == cost_micro_cents {
            let _: () = conn
                .expire(&monthly_key, 2764800) // 32 days
                .await
                .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        }

        debug_!(
            workspace_id = %workspace_id,
            cost_micro_cents = cost_micro_cents,
            "budget spend recorded"
        );

        Ok(())
    }

    /// Fire an alert notification asynchronously (non-blocking).
    ///
    /// Spawns a background task to send the notification so the pipeline
    /// is not blocked by webhook latency.
    #[allow(clippy::too_many_arguments)]
    fn fire_alert(
        &self,
        workspace_id: &str,
        route_id: &str,
        severity: AlertSeverity,
        alert_type: &str,
        message: String,
        status: &BudgetStatus,
        alert_threshold: f64,
        budget: &orthic_route_protocol::BudgetConfig,
    ) {
        let notifier = match self.alert_notifier.as_ref() {
            Some(n) => n.clone(),
            None => return,
        };
        let alert_config = match budget.alert.as_ref() {
            Some(c) => c,
            None => return,
        };

        // Determine usage and limit (prefer daily if available)
        let (usage, limit) = if let Some(daily_limit) = status.daily_limit_micro_cents {
            (status.daily_used_micro_cents as f64, daily_limit as f64)
        } else {
            (
                status.monthly_used_micro_cents as f64,
                status.monthly_limit_micro_cents.unwrap_or(0) as f64,
            )
        };

        let event = AlertEvent {
            workspace_id: workspace_id.to_string(),
            route_id: route_id.to_string(),
            severity,
            alert_type: alert_type.to_string(),
            message,
            current_usage: usage,
            limit,
            threshold: alert_threshold,
        };

        let cooldown = Duration::from_secs(alert_config.cooldown_seconds.unwrap_or(3600));
        let webhook_url = alert_config.webhook_url.clone();
        let channels = alert_config.channels.clone().unwrap_or_default();

        // Fire-and-forget notification (don't block pipeline)
        let workspace_id = workspace_id.to_string();
        let alert_type = alert_type.to_string();
        tokio::spawn(async move {
            notifier
                .notify(&event, webhook_url.as_deref(), &channels, cooldown)
                .await;
            debug_!(
                workspace_id = %workspace_id,
                alert_type = %alert_type,
                "budget alert notification dispatched"
            );
        });
    }

    /// Get current budget usage for a workspace.
    pub async fn get_usage(&self, workspace_id: &str) -> Result<(i64, i64), OrthicError> {
        let now = self.now_in_timezone();
        let day_bucket = now.format("%Y%m%d").to_string();
        let month_bucket = now.format("%Y%m").to_string();

        let mut conn = self.redis.clone();

        let daily_key = redis_keys::budget::daily(workspace_id, &day_bucket);
        let monthly_key = redis_keys::budget::monthly(workspace_id, &month_bucket);

        let daily: i64 = match conn.get(&daily_key).await {
            Ok(v) => v,
            Err(e) => {
                warn_!(
                    workspace_id = %workspace_id,
                    key = %daily_key,
                    error = %e,
                    "Redis GET failed for daily budget usage, defaulting to 0"
                );
                0
            }
        };
        let monthly: i64 = match conn.get(&monthly_key).await {
            Ok(v) => v,
            Err(e) => {
                warn_!(
                    workspace_id = %workspace_id,
                    key = %monthly_key,
                    error = %e,
                    "Redis GET failed for monthly budget usage, defaulting to 0"
                );
                0
            }
        };

        Ok((daily, monthly))
    }
}

#[async_trait]
impl Handler<PipelineContext> for BudgetHandler {
    fn name(&self) -> &'static str {
        "budget"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        // Check if budget is configured
        let Some(quota) = &auth.parsed_config.quota else {
            return Ok(()); // No quota config
        };
        let Some(budget) = &quota.budget else {
            return Ok(()); // No budget config
        };

        // Skip if no limits set
        if budget.daily_usd.is_none() && budget.monthly_usd.is_none() {
            return Ok(());
        }

        let workspace_id = &auth.api_key.workspace_id;
        let alert_threshold = budget.alert_threshold.unwrap_or(0.8);

        debug_!(
            logid = %ctx.logid,
            workspace_id = %workspace_id,
            daily_limit = ?budget.daily_usd,
            monthly_limit = ?budget.monthly_usd,
            "checking budget limits"
        );

        // Check budget
        let status = self
            .check_budget(
                workspace_id,
                budget.daily_usd,
                budget.monthly_usd,
                alert_threshold,
            )
            .await?;

        // Store budget status in context for metrics/logging
        ctx.insert("budget_status", status.clone());

        // Handle exceeded budget
        if status.daily_exceeded || status.monthly_exceeded {
            let action = budget.action.unwrap_or(BudgetAction::Alert);

            match action {
                BudgetAction::Block => {
                    warn_!(
                        logid = %ctx.logid,
                        workspace_id = %workspace_id,
                        daily_used = status.daily_used_micro_cents,
                        daily_limit = ?status.daily_limit_micro_cents,
                        monthly_used = status.monthly_used_micro_cents,
                        monthly_limit = ?status.monthly_limit_micro_cents,
                        "budget exceeded, blocking request"
                    );
                    // Send critical alert before blocking
                    self.fire_alert(
                        workspace_id,
                        &auth.route.id,
                        AlertSeverity::Critical,
                        "budget_exceeded",
                        "Budget exceeded, request blocked".to_string(),
                        &status,
                        alert_threshold,
                        budget,
                    );
                    return Err(OrthicError::new(
                        ErrorCode::QUOTA_EXCEEDED,
                        "Budget limit exceeded",
                    ));
                }
                BudgetAction::Alert => {
                    warn_!(
                        logid = %ctx.logid,
                        workspace_id = %workspace_id,
                        daily_used = status.daily_used_micro_cents,
                        monthly_used = status.monthly_used_micro_cents,
                        "budget exceeded, alert only (continuing)"
                    );
                    // Send critical alert but continue processing
                    self.fire_alert(
                        workspace_id,
                        &auth.route.id,
                        AlertSeverity::Critical,
                        "budget_exceeded",
                        "Budget exceeded, continuing (alert mode)".to_string(),
                        &status,
                        alert_threshold,
                        budget,
                    );
                }
                BudgetAction::Degrade => {
                    let degrade_config = budget.degrade.as_ref();
                    let current_model = &auth.target.model;

                    let degraded_model = degrade_config.and_then(|d| {
                        // Try model mapping first, then default model
                        d.model_mapping
                            .as_ref()
                            .and_then(|m| m.get(current_model).cloned())
                            .or_else(|| d.default_model.clone())
                    });

                    if let Some(ref new_model) = degraded_model {
                        warn_!(
                            logid = %ctx.logid,
                            workspace_id = %workspace_id,
                            original_model = %current_model,
                            degraded_model = %new_model,
                            daily_used = status.daily_used_micro_cents,
                            monthly_used = status.monthly_used_micro_cents,
                            "budget exceeded, degrading model"
                        );

                        // Store degraded model in context for downstream handlers
                        ctx.insert("degraded_model", new_model.clone());
                        ctx.insert("budget_degraded", true);

                        // Store original model for logging
                        ctx.insert("original_model_before_degrade", current_model.clone());

                        // Add degradation header flag (defaults to true)
                        if degrade_config.and_then(|d| d.add_header).unwrap_or(true) {
                            ctx.insert("add_degradation_header", true);
                        }
                    } else {
                        // No degrade config or no mapping found, fall back to alert
                        warn_!(
                            logid = %ctx.logid,
                            workspace_id = %workspace_id,
                            model = %current_model,
                            "budget exceeded, no degrade mapping found, alerting only"
                        );
                    }
                    // Send critical alert for budget exceeded (degrade mode)
                    self.fire_alert(
                        workspace_id,
                        &auth.route.id,
                        AlertSeverity::Critical,
                        "budget_exceeded",
                        format!(
                            "Budget exceeded, model degraded{}",
                            degraded_model
                                .as_ref()
                                .map(|m| format!(" to {}", m))
                                .unwrap_or_default()
                        ),
                        &status,
                        alert_threshold,
                        budget,
                    );
                }
            }
        } else if status.alert_triggered {
            debug_!(
                logid = %ctx.logid,
                workspace_id = %workspace_id,
                daily_used = status.daily_used_micro_cents,
                monthly_used = status.monthly_used_micro_cents,
                threshold = %alert_threshold,
                "budget alert threshold reached"
            );
            // Send warning alert for threshold reached
            self.fire_alert(
                workspace_id,
                &auth.route.id,
                AlertSeverity::Warning,
                "budget_threshold",
                format!(
                    "Budget usage reached {:.0}% of limit",
                    alert_threshold * 100.0
                ),
                &status,
                alert_threshold,
                budget,
            );
        }

        debug_!(
            logid = %ctx.logid,
            workspace_id = %workspace_id,
            "budget check passed"
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_budget_status_calculation() {
        let status = BudgetStatus {
            daily_used_micro_cents: 50_000_000,             // $50
            daily_limit_micro_cents: Some(100_000_000),     // $100
            monthly_used_micro_cents: 500_000_000,          // $500
            monthly_limit_micro_cents: Some(1_000_000_000), // $1000
            daily_exceeded: false,
            monthly_exceeded: false,
            alert_triggered: false,
        };

        assert!(!status.daily_exceeded);
        assert!(!status.monthly_exceeded);
    }

    #[test]
    fn test_budget_action_degrade_serde() {
        let action = BudgetAction::Degrade;
        let json = serde_json::to_string(&action).unwrap();
        assert_eq!(json, "\"degrade\"");
        let parsed: BudgetAction = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, action);
    }

    #[test]
    fn test_budget_exceeded() {
        let status = BudgetStatus {
            daily_used_micro_cents: 150_000_000,        // $150
            daily_limit_micro_cents: Some(100_000_000), // $100
            monthly_used_micro_cents: 500_000_000,
            monthly_limit_micro_cents: Some(1_000_000_000),
            daily_exceeded: true,
            monthly_exceeded: false,
            alert_triggered: true,
        };

        assert!(status.daily_exceeded);
        assert!(!status.monthly_exceeded);
    }
}
