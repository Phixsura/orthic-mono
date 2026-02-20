//! Failover policy.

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
pub struct CircuitBreaker {
    state: CircuitState,
    failure_count: u32,
    policy: FailoverPolicy,
}

impl CircuitBreaker {
    pub fn new(policy: FailoverPolicy) -> Self {
        Self {
            state: CircuitState::Closed,
            failure_count: 0,
            policy,
        }
    }

    pub fn state(&self) -> CircuitState {
        self.state
    }

    pub fn record_success(&mut self) {
        self.failure_count = 0;
        self.state = CircuitState::Closed;
    }

    pub fn record_failure(&mut self) {
        self.failure_count += 1;
        if self.failure_count >= self.policy.circuit_breaker_threshold {
            self.state = CircuitState::Open;
        }
    }

    pub fn is_available(&self) -> bool {
        self.state != CircuitState::Open
    }
}
