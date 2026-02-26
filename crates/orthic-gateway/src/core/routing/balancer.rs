//! Load balancing strategies.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Load balancing strategy.
#[derive(Debug, Clone, Copy)]
pub enum Strategy {
    RoundRobin,
    Random,
    LeastConnections,
    WeightedRoundRobin,
}

/// Load balancer.
pub struct LoadBalancer {
    strategy: Strategy,
    counter: AtomicUsize,
}

impl LoadBalancer {
    pub fn new(strategy: Strategy) -> Self {
        Self {
            strategy,
            counter: AtomicUsize::new(0),
        }
    }

    /// Select next endpoint index.
    pub fn select(&self, endpoints: usize) -> usize {
        if endpoints == 0 {
            return 0;
        }

        match self.strategy {
            Strategy::RoundRobin => self.counter.fetch_add(1, Ordering::Relaxed) % endpoints,
            Strategy::Random => {
                // Simple pseudo-random using counter
                let n = self.counter.fetch_add(1, Ordering::Relaxed);
                (n.wrapping_mul(2654435769)) % endpoints
            }
            // LeastConnections not yet implemented, use first endpoint
            Strategy::LeastConnections => 0,
            // WeightedRoundRobin not yet implemented, fall back to round-robin
            Strategy::WeightedRoundRobin => {
                self.counter.fetch_add(1, Ordering::Relaxed) % endpoints
            }
        }
    }
}

impl Default for LoadBalancer {
    fn default() -> Self {
        Self::new(Strategy::RoundRobin)
    }
}
