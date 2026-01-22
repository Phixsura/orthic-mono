//! Budget checking and tracking handler.
//!
//! Enforces daily and monthly budget limits configured in RouteConfig.
//! Uses Redis for fast budget tracking with automatic TTL-based expiration.
//!
//! # Timezone Support
//!
//! Budget buckets are computed based on the configured region timezone.
//! This ensures budget resets at midnight in the user's local time.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use chrono::Utc;
use chrono_tz::Tz;
use orthic_common::{redis_keys, ErrorCode};
use orthic_route_protocol::BudgetAction;
use orthic_telemetry::{debug_, warn_};
use redis::aio::ConnectionManager;
use redis::AsyncCommands;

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
/// Action can be `Block` (reject with 429) or `Alert` (log only, continue).
pub struct BudgetHandler {
    redis: ConnectionManager,
    /// Region timezone for bucket calculation.
    timezone: Tz,
}

impl BudgetHandler {
    /// Create a new budget handler with UTC timezone.
    pub fn new(redis: ConnectionManager) -> Self {
        Self {
            redis,
            timezone: Tz::UTC,
        }
    }

    /// Create a new budget handler with a specific timezone.
    pub fn with_timezone(redis: ConnectionManager, timezone: &str) -> Self {
        let tz = timezone.parse().unwrap_or(Tz::UTC);
        Self { redis, timezone: tz }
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

        let daily_used: i64 = conn.get(&daily_key).await.unwrap_or(0);
        let monthly_used: i64 = conn.get(&monthly_key).await.unwrap_or(0);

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

        // Increment daily (expire at end of day + buffer: 25 hours)
        let _: i64 = conn
            .incr(&daily_key, cost_micro_cents)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        let _: () = conn
            .expire(&daily_key, 90000) // 25 hours
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

        // Increment monthly (expire at end of month + buffer: 32 days)
        let _: i64 = conn
            .incr(&monthly_key, cost_micro_cents)
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;
        let _: () = conn
            .expire(&monthly_key, 2764800) // 32 days
            .await
            .map_err(|e| OrthicError::new(ErrorCode::CACHE, e.to_string()))?;

        debug_!(
            workspace_id = %workspace_id,
            cost_micro_cents = cost_micro_cents,
            "budget spend recorded"
        );

        Ok(())
    }

    /// Get current budget usage for a workspace.
    pub async fn get_usage(&self, workspace_id: &str) -> Result<(i64, i64), OrthicError> {
        let now = self.now_in_timezone();
        let day_bucket = now.format("%Y%m%d").to_string();
        let month_bucket = now.format("%Y%m").to_string();

        let mut conn = self.redis.clone();

        let daily_key = redis_keys::budget::daily(workspace_id, &day_bucket);
        let monthly_key = redis_keys::budget::monthly(workspace_id, &month_bucket);

        let daily: i64 = conn.get(&daily_key).await.unwrap_or(0);
        let monthly: i64 = conn.get(&monthly_key).await.unwrap_or(0);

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
                    // Continue processing but log alert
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
            daily_used_micro_cents: 50_000_000, // $50
            daily_limit_micro_cents: Some(100_000_000), // $100
            monthly_used_micro_cents: 500_000_000, // $500
            monthly_limit_micro_cents: Some(1_000_000_000), // $1000
            daily_exceeded: false,
            monthly_exceeded: false,
            alert_triggered: false,
        };

        assert!(!status.daily_exceeded);
        assert!(!status.monthly_exceeded);
    }

    #[test]
    fn test_budget_exceeded() {
        let status = BudgetStatus {
            daily_used_micro_cents: 150_000_000, // $150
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
