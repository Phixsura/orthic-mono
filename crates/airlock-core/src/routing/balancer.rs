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
            Strategy::RoundRobin => {
                self.counter.fetch_add(1, Ordering::Relaxed) % endpoints
            }
            Strategy::Random => {
                // Simple pseudo-random using counter
                let n = self.counter.fetch_add(1, Ordering::Relaxed);
                (n.wrapping_mul(2654435769)) % endpoints
            }
            Strategy::LeastConnections => {
                // TODO: track connection counts
                0
            }
            Strategy::WeightedRoundRobin => {
                // TODO: implement weighted selection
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
