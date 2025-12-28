//! Sliding window rate limiter.

use super::{RateLimitConfig, RateLimitResult, RateLimiter};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tracing::warn;

struct Window {
    count: u32,
    start: Instant,
}

/// Sliding window rate limiter.
pub struct SlidingWindow {
    config: RateLimitConfig,
    windows: Mutex<HashMap<String, Window>>,
}

impl SlidingWindow {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Clean up expired windows to prevent unbounded memory growth.
    /// Should be called periodically (e.g., every minute).
    pub fn cleanup(&self) {
        let mut windows = match self.windows.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                warn!("Rate limiter mutex was poisoned during cleanup, recovering");
                poisoned.into_inner()
            }
        };
        let now = Instant::now();
        windows.retain(|_, window| now.duration_since(window.start) < Duration::from_secs(60));
    }
}

impl RateLimiter for SlidingWindow {
    fn check(&self, key: &str) -> RateLimitResult {
        let windows = self.windows.lock().unwrap_or_else(|poisoned| {
            warn!(key = %key, "Rate limiter mutex was poisoned during check, recovering");
            poisoned.into_inner()
        });
        let now = Instant::now();

        if let Some(window) = windows.get(key) {
            let elapsed = now.duration_since(window.start);
            if elapsed < Duration::from_secs(1) && window.count >= self.config.requests_per_second {
                return RateLimitResult::Limited {
                    retry_after: Duration::from_secs(1) - elapsed,
                };
            }
        }

        RateLimitResult::Allowed
    }

    fn record(&self, key: &str) {
        let mut windows = self.windows.lock().unwrap_or_else(|poisoned| {
            warn!(key = %key, "Rate limiter mutex was poisoned during record, recovering");
            poisoned.into_inner()
        });
        let now = Instant::now();

        let window = windows.entry(key.to_string()).or_insert(Window {
            count: 0,
            start: now,
        });

        let elapsed = now.duration_since(window.start);
        if elapsed >= Duration::from_secs(1) {
            window.count = 1;
            window.start = now;
        } else {
            window.count += 1;
        }
    }
}
