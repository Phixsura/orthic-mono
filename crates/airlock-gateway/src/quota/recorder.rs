//! Usage recorder for persisting request metrics to database.

use crate::auth::AuthContext;
use orthic_storage::{NewUsageRecord, Store};
use orthic_telemetry::{debug_, warn_};

/// Usage recorder for persisting request metrics.
#[derive(Clone)]
pub struct UsageRecorder {
    store: Store,
}

impl UsageRecorder {
    /// Create a new usage recorder.
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Record usage to database (fire and forget).
    pub fn record(
        &self,
        ctx: &AuthContext,
        input_tokens: i32,
        output_tokens: i32,
        latency_ms: Option<i32>,
        status: &str,
        error_code: Option<&str>,
    ) {
        let is_byok = ctx.provider.source == "byok";
        let record = NewUsageRecord {
            api_key_id: ctx.api_key.id.clone(),
            endpoint_id: ctx.endpoint.id.clone(),
            provider_id: ctx.provider.id.clone(),
            owner_id: ctx.api_key.owner_id.clone(),
            model: ctx.endpoint.model.clone(),
            input_tokens,
            output_tokens,
            latency_ms,
            status: status.to_string(),
            error_code: error_code.map(|s| s.to_string()),
            provider_cost: None,
            service_fee: None,
            total_cost: None,
            is_byok,
        };

        let store = self.store.clone();
        tokio::spawn(async move {
            match store.record_usage(record).await {
                Ok(id) => {
                    debug_!(usage_id = id, "usage record saved");
                }
                Err(e) => {
                    warn_!(error = %e, "failed to save usage record");
                }
            }
        });
    }

    /// Record successful request.
    pub fn record_success(
        &self,
        ctx: &AuthContext,
        input_tokens: i32,
        output_tokens: i32,
        latency_ms: i32,
    ) {
        self.record(
            ctx,
            input_tokens,
            output_tokens,
            Some(latency_ms),
            "success",
            None,
        );
    }

    /// Record failed request.
    pub fn record_failure(&self, ctx: &AuthContext, latency_ms: i32, error_code: &str) {
        self.record(ctx, 0, 0, Some(latency_ms), "error", Some(error_code));
    }

    /// Record rate limited request.
    pub fn record_rate_limited(&self, ctx: &AuthContext) {
        self.record(ctx, 0, 0, None, "rate_limited", Some("quota_exceeded"));
    }
}
