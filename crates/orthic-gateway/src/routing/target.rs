//! Routing target definitions and configuration parsing.
//!
//! Defines the YAML structure for route configurations and target selection logic.

use super::smart::ProviderMetrics;
use orthic_route_protocol::RoutingStrategy;
use orthic_telemetry::warn_;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::LazyLock;

// Re-export the shared RoutingTarget from the protocol crate
pub use orthic_route_protocol::RoutingTarget;

/// Per-route round-robin counters.
///
/// Maps route_id -> counter for isolated round-robin sequencing per route.
///
/// NOTE: This map grows unboundedly as new route_ids are encountered and entries
/// are never evicted. Each entry is small (String key + AtomicUsize), so this is
/// acceptable for typical deployments with a bounded number of routes. If route
/// IDs are dynamic or user-generated, consider adding periodic eviction.
static ROUND_ROBIN_COUNTERS: LazyLock<dashmap::DashMap<String, AtomicUsize>> =
    LazyLock::new(dashmap::DashMap::new);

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
    /// Route ID for round-robin counter isolation (optional).
    route_id: Option<String>,
}

impl RoutingConfig {
    /// Create a new routing config with targets.
    pub fn new(targets: Vec<RoutingTarget>) -> Self {
        Self {
            targets,
            route_id: None,
        }
    }

    /// Create a new routing config with route ID for round-robin isolation.
    pub fn with_route_id(targets: Vec<RoutingTarget>, route_id: String) -> Self {
        Self {
            targets,
            route_id: Some(route_id),
        }
    }

    /// Parse routing config from YAML string.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        let parsed: orthic_route_protocol::RoutingConfig = serde_yaml::from_str(yaml)?;
        Ok(Self {
            targets: parsed.targets,
            route_id: None,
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
            RoutingStrategy::Semantic => {
                warn_!(
                    route_id = ?self.route_id,
                    "semantic routing not yet implemented, using first target"
                );
                self.targets.first()
            }
            // Smart routing delegates to select_target_smart with no config
            RoutingStrategy::Smart => self.select_target_smart(None, None),
        }
    }

    /// Select a target using smart routing with provider metrics.
    ///
    /// Uses `ProviderMetrics` to pick the best target based on the optimization
    /// goal defined in `SmartRoutingConfig`. Falls back to round-robin when
    /// no metrics are available yet.
    pub fn select_target_smart<'a>(
        &'a self,
        smart_config: Option<&'a orthic_route_protocol::SmartRoutingConfig>,
        provider_metrics: Option<&ProviderMetrics>,
    ) -> Option<&'a RoutingTarget> {
        if self.targets.is_empty() {
            return None;
        }

        let metrics = match provider_metrics {
            Some(m) => m,
            None => return self.select_round_robin(),
        };

        // Use candidates from smart config if provided, otherwise use regular targets
        let candidates = smart_config
            .and_then(|c| c.candidates.as_ref())
            .unwrap_or(&self.targets);

        if candidates.is_empty() {
            return self.targets.first();
        }

        let optimize_for = smart_config
            .and_then(|c| c.optimize_for)
            .unwrap_or(orthic_route_protocol::SmartOptimizeFor::Balanced);

        let constraints = smart_config.and_then(|c| c.constraints.as_ref());

        match metrics.select_best(candidates, optimize_for, constraints) {
            Some(idx) => candidates.get(idx),
            // All candidates filtered by constraints, fall back to round-robin
            None => self.select_round_robin(),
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
    ///
    /// Uses per-route counters when route_id is set, otherwise falls back to a global counter.
    fn select_round_robin(&self) -> Option<&RoutingTarget> {
        let key = self
            .route_id
            .clone()
            .unwrap_or_else(|| "_global_".to_string());
        let counter = ROUND_ROBIN_COUNTERS
            .entry(key)
            .or_insert_with(|| AtomicUsize::new(0));
        let idx = counter.fetch_add(1, Ordering::Relaxed) % self.targets.len();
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
    pub fn with_fallbacks(
        provider_id: String,
        model: String,
        fallbacks: Vec<RoutingTarget>,
    ) -> Self {
        Self {
            provider_id,
            model,
            fallbacks,
        }
    }
}

/// Generate random u32 for weighted selection.
fn rand_u32() -> u32 {
    use rand::Rng;
    rand::rng().random()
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
