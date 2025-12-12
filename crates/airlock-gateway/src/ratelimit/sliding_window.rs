//! Sliding window rate limiter.

use super::{RateLimitConfig, RateLimitResult, RateLimiter};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
}

impl RateLimiter for SlidingWindow {
    fn check(&self, key: &str) -> RateLimitResult {
        let mut windows = self.windows.lock().unwrap();
        let now = Instant::now();

        if let Some(window) = windows.get(key) {
            let elapsed = now.duration_since(window.start);
            if elapsed < Duration::from_secs(1) {
                if window.count >= self.config.requests_per_second {
                    return RateLimitResult::Limited {
                        retry_after: Duration::from_secs(1) - elapsed,
                    };
                }
            }
        }

        RateLimitResult::Allowed
    }

    fn record(&self, key: &str) {
        let mut windows = self.windows.lock().unwrap();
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
