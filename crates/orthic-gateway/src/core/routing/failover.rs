//! Failover policy.
//!
//! Note: This module is currently unused in production. The enterprise gateway
//! uses smart routing (see `hooks/forward.rs`) with provider-level failover
//! instead of this circuit breaker. Kept for potential future use with the
//! core `ProxyService` direct-forwarding path.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

/// Failover configuration.
#[derive(Debug, Clone)]
pub struct FailoverPolicy {
    pub max_retries: u32,
    pub retry_delay: Duration,
    pub circuit_breaker_threshold: u32,
    pub circuit_breaker_timeout: Duration,
}

impl Default for FailoverPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            retry_delay: Duration::from_millis(100),
            circuit_breaker_threshold: 5,
            circuit_breaker_timeout: Duration::from_secs(30),
        }
    }
}

/// Circuit breaker state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

/// Circuit breaker for endpoint health.
///
/// Uses atomics for thread-safe concurrent access without a Mutex.
/// The `opened_at` timestamp enables HalfOpen transition: after
/// `circuit_breaker_timeout` elapses, the breaker moves to HalfOpen
/// to allow a probe request through.
pub struct CircuitBreaker {
    failure_count: AtomicU32,
    /// Timestamp (millis since epoch) when the breaker opened.
    /// 0 means never opened (Closed state).
    opened_at: AtomicU64,
    policy: FailoverPolicy,
}

impl CircuitBreaker {
    pub fn new(policy: FailoverPolicy) -> Self {
        Self {
            failure_count: AtomicU32::new(0),
            opened_at: AtomicU64::new(0),
            policy,
        }
    }

    fn now_millis() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn state(&self) -> CircuitState {
        let opened = self.opened_at.load(Ordering::SeqCst);
        if opened == 0 {
            return CircuitState::Closed;
        }
        let elapsed = Self::now_millis().saturating_sub(opened);
        if elapsed >= self.policy.circuit_breaker_timeout.as_millis() as u64 {
            CircuitState::HalfOpen
        } else {
            CircuitState::Open
        }
    }

    pub fn record_success(&self) {
        self.failure_count.store(0, Ordering::SeqCst);
        self.opened_at.store(0, Ordering::SeqCst);
    }

    pub fn record_failure(&self) {
        let count = self.failure_count.fetch_add(1, Ordering::SeqCst) + 1;
        if count >= self.policy.circuit_breaker_threshold {
            // Only set opened_at if not already set (CAS to avoid resetting timer)
            self.opened_at
                .compare_exchange(0, Self::now_millis(), Ordering::SeqCst, Ordering::SeqCst)
                .ok();
        }
    }

    pub fn is_available(&self) -> bool {
        self.state() != CircuitState::Open
    }
}
