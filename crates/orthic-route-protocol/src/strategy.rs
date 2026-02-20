//! Routing strategy definitions.

use serde::{Deserialize, Serialize};
use std::str::FromStr;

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

}

impl FromStr for RoutingStrategy {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "single" => Ok(RoutingStrategy::Single),
            "fallback" => Ok(RoutingStrategy::Fallback),
            "weighted" => Ok(RoutingStrategy::Weighted),
            "round_robin" => Ok(RoutingStrategy::RoundRobin),
            "semantic" => Ok(RoutingStrategy::Semantic),
            "smart" => Ok(RoutingStrategy::Smart),
            _ => Err(()),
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
        assert_eq!("single".parse(), Ok(RoutingStrategy::Single));
        assert_eq!("fallback".parse(), Ok(RoutingStrategy::Fallback));
        assert_eq!("weighted".parse(), Ok(RoutingStrategy::Weighted));
        assert_eq!("round_robin".parse(), Ok(RoutingStrategy::RoundRobin));
        assert_eq!("semantic".parse(), Ok(RoutingStrategy::Semantic));
        assert_eq!("smart".parse(), Ok(RoutingStrategy::Smart));
        assert!("invalid".parse::<RoutingStrategy>().is_err());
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
