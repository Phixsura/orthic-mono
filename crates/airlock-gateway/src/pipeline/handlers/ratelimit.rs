//! Rate limiting handler.

use crate::pipeline::dag::{Handler, PipelineContext, StepError};
use crate::ratelimit::{RateLimitResult, RateLimiter};
use async_trait::async_trait;
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

/// Handler for rate limiting.
///
/// Uses a pluggable RateLimiter implementation to check and record requests.
pub struct RateLimitHandler<L: RateLimiter> {
    limiter: Arc<L>,
    /// Key generator function: extracts rate limit key from context.
    key_fn: KeyFn,
}

type KeyFn = fn(&PipelineContext) -> Option<String>;

impl<L: RateLimiter + 'static> RateLimitHandler<L> {
    /// Create a new rate limit handler with default key extraction (api_key_id).
    pub fn new(limiter: Arc<L>) -> Self {
        Self {
            limiter,
            key_fn: default_key_fn,
        }
    }

    /// Create a new rate limit handler with custom key extraction.
    pub fn with_key_fn(limiter: Arc<L>, key_fn: KeyFn) -> Self {
        Self { limiter, key_fn }
    }
}

/// Default key extraction: uses api_key_id from auth context.
fn default_key_fn(ctx: &PipelineContext) -> Option<String> {
    ctx.auth.as_ref().map(|a| a.api_key.id.clone())
}

/// Key extraction by owner_id (for per-tenant limits).
#[allow(dead_code)]
pub fn owner_key_fn(ctx: &PipelineContext) -> Option<String> {
    ctx.auth.as_ref().map(|a| a.api_key.owner_id.clone())
}

/// Key extraction by endpoint_id (for per-endpoint limits).
#[allow(dead_code)]
pub fn endpoint_key_fn(ctx: &PipelineContext) -> Option<String> {
    ctx.auth.as_ref().map(|a| a.endpoint.id.clone())
}

#[async_trait]
impl<L: RateLimiter + 'static> Handler<PipelineContext> for RateLimitHandler<L> {
    fn name(&self) -> &'static str {
        "ratelimit"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        let key = match (self.key_fn)(ctx) {
            Some(k) => k,
            None => {
                debug_!(
                    request_id = %ctx.request_id,
                    "rate limit skipped: no key available"
                );
                return Ok(());
            }
        };

        debug_!(
            request_id = %ctx.request_id,
            key = %key,
            "checking rate limit"
        );

        match self.limiter.check(&key) {
            RateLimitResult::Allowed => {
                // Record this request
                self.limiter.record(&key);
                debug_!(
                    request_id = %ctx.request_id,
                    key = %key,
                    "rate limit check passed"
                );
                Ok(())
            }
            RateLimitResult::Limited { retry_after } => {
                warn_!(
                    request_id = %ctx.request_id,
                    key = %key,
                    retry_after_secs = retry_after.as_secs(),
                    "rate limited"
                );

                // Store retry-after in context for response headers
                ctx.insert("rate_limit_retry_after", retry_after.as_secs());

                Err(StepError::rate_limited(
                    "ratelimit",
                    format!(
                        "Rate limit exceeded. Retry after {} seconds.",
                        retry_after.as_secs()
                    ),
                ))
            }
        }
    }
}

/// No-op rate limiter for testing or disabled rate limiting.
pub struct NoopRateLimiter;

impl RateLimiter for NoopRateLimiter {
    fn check(&self, _key: &str) -> RateLimitResult {
        RateLimitResult::Allowed
    }

    fn record(&self, _key: &str) {
        // No-op
    }
}
