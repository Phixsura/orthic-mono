//! Rate limiter.

use std::time::Duration;

/// Rate limit configuration.
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    pub requests_per_second: u32,
    pub burst: u32,
}

/// Rate limit result.
#[derive(Debug)]
pub enum RateLimitResult {
    Allowed,
    Limited { retry_after: Duration },
}

/// Rate limiter trait.
pub trait RateLimiter: Send + Sync {
    fn check(&self, key: &str) -> RateLimitResult;
    fn record(&self, key: &str);
}
