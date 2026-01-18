//! Routing target definitions and configuration parsing.
//!
//! Defines the YAML structure for route configurations and target selection logic.

use orthic_route_protocol::RoutingStrategy;
use std::sync::atomic::{AtomicUsize, Ordering};

// Re-export the shared RoutingTarget from the protocol crate
pub use orthic_route_protocol::RoutingTarget;

/// Parsed routing configuration from YAML.
///
/// This is a gateway-specific wrapper around the shared RoutingConfig
/// that adds target selection logic.
///
/// Example YAML:
/// ```yaml
/// targets:
///   - provider_id: "prv_abc123"
///     model: "gpt-4"
///     weight: 80
///   - provider_id: "prv_def456"
///     model: "claude-3-opus"
///     weight: 20
/// ```
#[derive(Debug, Clone, Default)]
pub struct RoutingConfig {
    /// List of routing targets.
    pub targets: Vec<RoutingTarget>,
}

impl RoutingConfig {
    /// Parse routing config from YAML string.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        let parsed: orthic_route_protocol::RoutingConfig = serde_yaml::from_str(yaml)?;
        Ok(Self {
            targets: parsed.targets,
        })
    }

    /// Select a target based on the routing strategy.
    pub fn select_target(&self, strategy: RoutingStrategy) -> Option<&RoutingTarget> {
        if self.targets.is_empty() {
            return None;
        }

        match strategy {
            RoutingStrategy::Single => self.targets.first(),
            RoutingStrategy::Fallback => self.targets.first(),
            RoutingStrategy::Weighted => self.select_weighted(),
            RoutingStrategy::RoundRobin => self.select_round_robin(),
            // Semantic/Smart routing not yet implemented, fall back to first target
            RoutingStrategy::Semantic => self.targets.first(),
            RoutingStrategy::Smart => self.targets.first(),
        }
    }

    /// Select next target using weighted random selection.
    fn select_weighted(&self) -> Option<&RoutingTarget> {
        let total_weight: u32 = self.targets.iter().map(|t| t.weight.unwrap_or(100)).sum();
        if total_weight == 0 {
            return self.targets.first();
        }

        let mut rng_value = rand_u32() % total_weight;
        for target in &self.targets {
            let weight = target.weight.unwrap_or(100);
            if rng_value < weight {
                return Some(target);
            }
            rng_value -= weight;
        }
        self.targets.last()
    }

    /// Select next target using round-robin.
    fn select_round_robin(&self) -> Option<&RoutingTarget> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let idx = COUNTER.fetch_add(1, Ordering::Relaxed) % self.targets.len();
        self.targets.get(idx)
    }

    /// Get ordered targets for fallback strategy.
    pub fn fallback_targets(&self) -> impl Iterator<Item = &RoutingTarget> {
        self.targets.iter()
    }
}

/// Resolved target ready for forwarding.
#[derive(Debug, Clone)]
pub struct ResolvedTarget {
    /// Provider ID to forward to.
    pub provider_id: String,
    /// Model name to use.
    pub model: String,
    /// Fallback targets (for fallback strategy).
    pub fallbacks: Vec<RoutingTarget>,
}

impl ResolvedTarget {
    /// Create a new resolved target with no fallbacks.
    pub fn new(provider_id: String, model: String) -> Self {
        Self {
            provider_id,
            model,
            fallbacks: Vec::new(),
        }
    }

    /// Create a resolved target with fallbacks.
    pub fn with_fallbacks(provider_id: String, model: String, fallbacks: Vec<RoutingTarget>) -> Self {
        Self {
            provider_id,
            model,
            fallbacks,
        }
    }
}

/// Simple random u32 using system time.
fn rand_u32() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_routing_config() {
        let yaml = r#"
targets:
  - provider_id: "prv_abc123"
    model: "gpt-4"
    weight: 80
  - provider_id: "prv_def456"
    model: "claude-3-opus"
    weight: 20
"#;
        let config = RoutingConfig::from_yaml(yaml).unwrap();
        assert_eq!(config.targets.len(), 2);
        assert_eq!(config.targets[0].provider_id, "prv_abc123");
        assert_eq!(config.targets[0].model, "gpt-4");
        assert_eq!(config.targets[0].weight, Some(80));
    }

    #[test]
    fn test_single_strategy() {
        let yaml = r#"
targets:
  - provider_id: "prv_1"
    model: "model-a"
  - provider_id: "prv_2"
    model: "model-b"
"#;
        let config = RoutingConfig::from_yaml(yaml).unwrap();
        let target = config.select_target(RoutingStrategy::Single).unwrap();
        assert_eq!(target.provider_id, "prv_1");
    }

    #[test]
    fn test_round_robin_strategy() {
        let yaml = r#"
targets:
  - provider_id: "prv_1"
    model: "model-a"
  - provider_id: "prv_2"
    model: "model-b"
"#;
        let config = RoutingConfig::from_yaml(yaml).unwrap();

        // Should cycle through targets
        let t1 = config.select_target(RoutingStrategy::RoundRobin).unwrap();
        let t2 = config.select_target(RoutingStrategy::RoundRobin).unwrap();

        // They should be different (assuming counter progresses)
        assert!(t1.provider_id != t2.provider_id || config.targets.len() == 1);
    }
}
