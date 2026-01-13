//! Routing strategy definitions.

use serde::{Deserialize, Serialize};

/// Routing strategy for target selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoutingStrategy {
    /// Use the first target only (default).
    #[default]
    Single,
    /// Try targets in order until one succeeds.
    Fallback,
    /// Random selection based on weights.
    Weighted,
    /// Cycle through targets evenly.
    RoundRobin,
    /// Select based on request intent (requires ML).
    Semantic,
    /// Auto-select based on cost/latency/quality.
    Smart,
}

impl RoutingStrategy {
    /// Convert to string representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            RoutingStrategy::Single => "single",
            RoutingStrategy::Fallback => "fallback",
            RoutingStrategy::Weighted => "weighted",
            RoutingStrategy::RoundRobin => "round_robin",
            RoutingStrategy::Semantic => "semantic",
            RoutingStrategy::Smart => "smart",
        }
    }

    /// Parse from string.
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "single" => Some(RoutingStrategy::Single),
            "fallback" => Some(RoutingStrategy::Fallback),
            "weighted" => Some(RoutingStrategy::Weighted),
            "round_robin" => Some(RoutingStrategy::RoundRobin),
            "semantic" => Some(RoutingStrategy::Semantic),
            "smart" => Some(RoutingStrategy::Smart),
            _ => None,
        }
    }
}

impl std::fmt::Display for RoutingStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_routing_strategy_from_str() {
        assert_eq!(RoutingStrategy::from_str("single"), Some(RoutingStrategy::Single));
        assert_eq!(RoutingStrategy::from_str("fallback"), Some(RoutingStrategy::Fallback));
        assert_eq!(RoutingStrategy::from_str("weighted"), Some(RoutingStrategy::Weighted));
        assert_eq!(RoutingStrategy::from_str("round_robin"), Some(RoutingStrategy::RoundRobin));
        assert_eq!(RoutingStrategy::from_str("semantic"), Some(RoutingStrategy::Semantic));
        assert_eq!(RoutingStrategy::from_str("smart"), Some(RoutingStrategy::Smart));
        assert_eq!(RoutingStrategy::from_str("invalid"), None);
    }

    #[test]
    fn test_routing_strategy_as_str() {
        assert_eq!(RoutingStrategy::Single.as_str(), "single");
        assert_eq!(RoutingStrategy::Fallback.as_str(), "fallback");
        assert_eq!(RoutingStrategy::Weighted.as_str(), "weighted");
        assert_eq!(RoutingStrategy::RoundRobin.as_str(), "round_robin");
        assert_eq!(RoutingStrategy::Semantic.as_str(), "semantic");
        assert_eq!(RoutingStrategy::Smart.as_str(), "smart");
    }

    #[test]
    fn test_serde_roundtrip() {
        let strategy = RoutingStrategy::Fallback;
        let json = serde_json::to_string(&strategy).unwrap();
        assert_eq!(json, "\"fallback\"");
        let parsed: RoutingStrategy = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, strategy);
    }
}
