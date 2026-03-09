//! Simple in-memory rate limiter for auth endpoints.
//!
//! Uses a fixed-window counter per client IP to prevent brute-force attacks
//! on login, register, and password reset endpoints.

use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use dashmap::DashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Per-IP fixed-window rate limiter.
#[derive(Clone)]
pub struct AuthRateLimiter {
    /// IP -> (count, window_start)
    requests: Arc<DashMap<String, (u32, Instant)>>,
    max_requests: u32,
    window: Duration,
}

impl AuthRateLimiter {
    pub fn new(max_requests: u32, window_secs: u64) -> Self {
        Self {
            requests: Arc::new(DashMap::new()),
            max_requests,
            window: Duration::from_secs(window_secs),
        }
    }

    /// Check if the request is allowed. Returns true if under the limit.
    pub fn check(&self, ip: &str) -> bool {
        let now = Instant::now();
        let mut entry = self.requests.entry(ip.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) > self.window {
            // Window expired, reset
            entry.0 = 1;
            entry.1 = now;
            true
        } else if entry.0 < self.max_requests {
            entry.0 += 1;
            true
        } else {
            false
        }
    }
}

/// Rate limiting middleware that extracts client IP from headers.
pub async fn rate_limit_middleware(
    State(limiter): State<AuthRateLimiter>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let ip = extract_ip(request.headers());
    if !limiter.check(&ip) {
        return (StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded").into_response();
    }
    next.run(request).await
}

/// Extract client IP from X-Forwarded-For or X-Real-IP headers.
fn extract_ip(headers: &axum::http::HeaderMap) -> String {
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first_ip) = xff.split(',').next() {
            return first_ip.trim().to_string();
        }
    }
    if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        return xri.to_string();
    }
    "unknown".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_allows_under_limit() {
        let limiter = AuthRateLimiter::new(3, 60);
        assert!(limiter.check("127.0.0.1"));
        assert!(limiter.check("127.0.0.1"));
        assert!(limiter.check("127.0.0.1"));
    }

    #[test]
    fn test_rate_limiter_blocks_over_limit() {
        let limiter = AuthRateLimiter::new(2, 60);
        assert!(limiter.check("127.0.0.1"));
        assert!(limiter.check("127.0.0.1"));
        assert!(!limiter.check("127.0.0.1"));
    }

    #[test]
    fn test_rate_limiter_separate_ips() {
        let limiter = AuthRateLimiter::new(1, 60);
        assert!(limiter.check("10.0.0.1"));
        assert!(!limiter.check("10.0.0.1"));
        assert!(limiter.check("10.0.0.2"));
    }
}
