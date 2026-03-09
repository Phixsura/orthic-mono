//! Provider Key Selector for multi-key load balancing.
//!
//! Selects provider keys based on configured strategies:
//! - Weighted: Probabilistic selection based on weight
//! - RoundRobin: Sequential rotation through keys
//! - Random: Random selection from available keys
//! - Fallback: Priority-ordered with failover
//! - LeastCost: Selects key with lowest current_cost_usd

use crate::quota::QuotaChecker;
use orthic_storage::{HealthStatus, KeySelectionMode, ProviderKey, Store};
use orthic_telemetry::{debug_, info_, warn_};
use rand::Rng;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Provider Key Selector state.
#[derive(Clone)]
pub struct ProviderKeySelector {
    store: Store,
    /// Round-robin counter per provider (provider_id -> counter).
    ///
    /// NOTE: This map grows unboundedly as new provider_ids are encountered and
    /// entries are never evicted. Each entry is small (String key + AtomicUsize),
    /// so this is acceptable for typical deployments with a bounded number of
    /// providers. If provider IDs are dynamic, consider adding periodic eviction.
    round_robin_counters: Arc<dashmap::DashMap<String, AtomicUsize>>,
}

impl ProviderKeySelector {
    /// Create a new key selector.
    pub fn new(store: Store) -> Self {
        Self {
            store,
            round_robin_counters: Arc::new(dashmap::DashMap::new()),
        }
    }

    /// Select a provider key based on the provider's selection mode.
    ///
    /// Returns None if no available keys exist.
    pub async fn select(&self, provider_id: &str, mode: KeySelectionMode) -> Option<ProviderKey> {
        // Get enabled, healthy keys within cost limits
        let keys = match self.store.list_enabled_provider_keys(provider_id).await {
            Ok(keys) => keys,
            Err(e) => {
                warn_!(provider_id = %provider_id, error = %e, "failed to list provider keys");
                return None;
            }
        };

        // Filter to only usable keys (healthy/degraded, within cost limit)
        let usable_keys: Vec<ProviderKey> = keys.into_iter().filter(|k| k.can_use()).collect();

        if usable_keys.is_empty() {
            debug_!(provider_id = %provider_id, "no usable provider keys available");
            return None;
        }

        debug_!(
            provider_id = %provider_id,
            mode = ?mode,
            available_keys = usable_keys.len(),
            "selecting provider key"
        );

        let selected = match mode {
            KeySelectionMode::Weighted => self.select_weighted(&usable_keys),
            KeySelectionMode::RoundRobin => self.select_round_robin(provider_id, &usable_keys),
            KeySelectionMode::Random => self.select_random(&usable_keys),
            KeySelectionMode::Fallback => self.select_fallback(&usable_keys),
            KeySelectionMode::LeastCost => self.select_least_cost(&usable_keys),
        };

        if let Some(ref key) = selected {
            info_!(
                provider_id = %provider_id,
                key_id = %key.id,
                key_name = %key.name,
                mode = ?mode,
                "provider key selected"
            );
        }

        selected
    }

    /// Select a provider key with quota checking.
    ///
    /// Tries keys in preference order until one passes quota checks.
    /// For Fallback mode, tries keys by priority.
    /// For other modes, tries the preferred key first, then falls back to others.
    ///
    /// NOTE: There is a brief TOCTOU window between fetching the key list from
    /// the database and checking quota. Keys could be added, removed, or have
    /// their health/cost updated during this window. This is acceptable because:
    /// - Key changes are infrequent (admin operations, not per-request)
    /// - The worst case is selecting a just-disabled key, which will fail at
    ///   the provider and trigger fallback/retry
    pub async fn select_with_quota(
        &self,
        provider_id: &str,
        mode: KeySelectionMode,
        quota: &QuotaChecker,
    ) -> Option<ProviderKey> {
        // Get enabled, healthy keys within cost limits
        let keys = match self.store.list_enabled_provider_keys(provider_id).await {
            Ok(keys) => keys,
            Err(e) => {
                warn_!(provider_id = %provider_id, error = %e, "failed to list provider keys");
                return None;
            }
        };

        // Filter to only usable keys (healthy/degraded, within cost limit)
        let usable_keys: Vec<ProviderKey> = keys.into_iter().filter(|k| k.can_use()).collect();

        if usable_keys.is_empty() {
            debug_!(provider_id = %provider_id, "no usable provider keys available");
            return None;
        }

        debug_!(
            provider_id = %provider_id,
            mode = ?mode,
            available_keys = usable_keys.len(),
            "selecting provider key with quota check"
        );

        // Get ordered list of keys to try
        let ordered_keys = self.order_by_preference(&usable_keys, provider_id, mode);

        // Try each key until one passes quota checks
        for key in ordered_keys {
            // Check quota limits (RPM and RPD)
            match quota
                .check_provider_key_request(&key.id, key.rate_limit_rpm, key.rate_limit_rpd)
                .await
            {
                Ok(()) => {
                    info_!(
                        provider_id = %provider_id,
                        key_id = %key.id,
                        key_name = %key.name,
                        mode = ?mode,
                        "provider key selected (quota passed)"
                    );
                    return Some(key);
                }
                Err(e) => {
                    debug_!(
                        provider_id = %provider_id,
                        key_id = %key.id,
                        error = %e,
                        "provider key quota exceeded, trying next"
                    );
                    // Try next key
                    continue;
                }
            }
        }

        warn_!(
            provider_id = %provider_id,
            mode = ?mode,
            "all provider keys exceeded quota limits"
        );
        None
    }

    /// Order keys by selection preference based on mode.
    fn order_by_preference(
        &self,
        keys: &[ProviderKey],
        provider_id: &str,
        mode: KeySelectionMode,
    ) -> Vec<ProviderKey> {
        match mode {
            KeySelectionMode::Fallback => {
                // Sort by priority (lower = higher precedence), then by health
                let mut sorted = keys.to_vec();
                sorted.sort_by(|a, b| {
                    let pri_cmp = a.priority.cmp(&b.priority);
                    if pri_cmp != std::cmp::Ordering::Equal {
                        return pri_cmp;
                    }
                    let a_healthy = a.health() == HealthStatus::Healthy;
                    let b_healthy = b.health() == HealthStatus::Healthy;
                    b_healthy.cmp(&a_healthy)
                });
                sorted
            }
            KeySelectionMode::LeastCost => {
                // Sort by cost (lowest first)
                let mut sorted = keys.to_vec();
                sorted.sort_by(|a, b| a.current_cost_usd.cmp(&b.current_cost_usd));
                sorted
            }
            KeySelectionMode::Weighted => {
                // Sort by weight (highest first for fallback)
                let mut sorted = keys.to_vec();
                sorted.sort_by(|a, b| b.weight.cmp(&a.weight));
                sorted
            }
            KeySelectionMode::RoundRobin => {
                // Start from current position
                let counter = self
                    .round_robin_counters
                    .entry(provider_id.to_string())
                    .or_insert_with(|| AtomicUsize::new(0));
                let start = counter.load(Ordering::Relaxed) % keys.len();
                let mut result = Vec::with_capacity(keys.len());
                for i in 0..keys.len() {
                    let idx = (start + i) % keys.len();
                    result.push(keys[idx].clone());
                }
                result
            }
            KeySelectionMode::Random => {
                // Shuffle for random order fallback
                let mut shuffled = keys.to_vec();
                use rand::seq::SliceRandom;
                shuffled.shuffle(&mut rand::rng());
                shuffled
            }
        }
    }

    /// Weighted selection: higher weight = more likely to be selected.
    ///
    /// Uses weighted random selection where probability is proportional to weight.
    fn select_weighted(&self, keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }

        let total_weight: i32 = keys.iter().map(|k| k.weight.max(1)).sum();
        if total_weight == 0 {
            return keys.first().cloned();
        }

        let mut rng = rand::rng();
        let target = rng.random_range(0..total_weight);

        let mut cumulative = 0;
        for key in keys {
            cumulative += key.weight.max(1);
            if cumulative > target {
                return Some(key.clone());
            }
        }

        keys.last().cloned()
    }

    /// Round-robin selection: rotates through keys sequentially.
    ///
    /// Maintains a per-provider counter to track position.
    fn select_round_robin(&self, provider_id: &str, keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }

        // Get or create counter for this provider
        let counter = self
            .round_robin_counters
            .entry(provider_id.to_string())
            .or_insert_with(|| AtomicUsize::new(0));

        // Get current index and increment
        let index = counter.fetch_add(1, Ordering::Relaxed) % keys.len();
        keys.get(index).cloned()
    }

    /// Random selection: randomly picks from available keys.
    fn select_random(&self, keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }

        let mut rng = rand::rng();
        let index = rng.random_range(0..keys.len());
        keys.get(index).cloned()
    }

    /// Fallback selection: uses priority order, lower priority value = higher precedence.
    ///
    /// Keys are sorted by priority, and the first available key is returned.
    /// If the highest priority key fails, the next one is used.
    fn select_fallback(&self, keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }

        // Sort by priority (lower = higher precedence), then by health status
        let mut sorted: Vec<_> = keys.to_vec();
        sorted.sort_by(|a, b| {
            // Primary: priority (ascending)
            let pri_cmp = a.priority.cmp(&b.priority);
            if pri_cmp != std::cmp::Ordering::Equal {
                return pri_cmp;
            }
            // Secondary: prefer healthy over degraded
            let a_healthy = a.health() == HealthStatus::Healthy;
            let b_healthy = b.health() == HealthStatus::Healthy;
            b_healthy.cmp(&a_healthy)
        });

        sorted.first().cloned()
    }

    /// Least-cost selection: picks the key with lowest current_cost_usd.
    ///
    /// Useful for distributing load based on cost tracking.
    fn select_least_cost(&self, keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }

        keys.iter()
            .min_by(|a, b| a.current_cost_usd.cmp(&b.current_cost_usd))
            .cloned()
    }

    /// Report success for a key (resets error count).
    pub async fn report_success(&self, key_id: &str) {
        if let Err(e) = self
            .store
            .update_provider_key_health(key_id, true, None)
            .await
        {
            warn_!(key_id = %key_id, error = %e, "failed to update key health on success");
        }
    }

    /// Report failure for a key (increments error count).
    pub async fn report_failure(&self, key_id: &str, error_message: Option<&str>) {
        if let Err(e) = self
            .store
            .update_provider_key_health(key_id, false, error_message)
            .await
        {
            warn_!(key_id = %key_id, error = %e, "failed to update key health on failure");
        }
    }

    /// Update cost for a key after successful request.
    pub async fn record_cost(&self, key_id: &str, cost: rust_decimal::Decimal) {
        if let Err(e) = self.store.update_provider_key_cost(key_id, cost).await {
            warn_!(key_id = %key_id, error = %e, "failed to update key cost");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    fn mock_key(id: &str, weight: i32, priority: i32, cost: f64) -> ProviderKey {
        ProviderKey {
            id: id.to_string(),
            provider_id: "prov_test".to_string(),
            workspace_id: "ws_test".to_string(),
            organization_id: "org_test".to_string(),
            name: format!("Key {}", id),
            description: None,
            encrypted_key: "encrypted".to_string(),
            key_nonce: "nonce".to_string(),
            key_prefix: Some("sk-test...".to_string()),
            enabled: true,
            weight,
            priority,
            rate_limit_rpm: None,
            rate_limit_tpm: None,
            rate_limit_rpd: None,
            rate_limit_tpd: None,
            max_cost_usd: None,
            current_cost_usd: Decimal::from_f64_retain(cost).unwrap_or_default(),
            cost_reset_at: None,
            health_status: "healthy".to_string(),
            last_used_at: None,
            last_error: None,
            error_count: 0,
            consecutive_failures: 0,
            creator_id: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            rotated_at: None,
        }
    }

    /// Helper: select by fallback (priority order) - extracted for testing.
    fn select_fallback_impl(keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }
        let mut sorted: Vec<_> = keys.to_vec();
        sorted.sort_by(|a, b| {
            let pri_cmp = a.priority.cmp(&b.priority);
            if pri_cmp != std::cmp::Ordering::Equal {
                return pri_cmp;
            }
            let a_healthy = a.health() == HealthStatus::Healthy;
            let b_healthy = b.health() == HealthStatus::Healthy;
            b_healthy.cmp(&a_healthy)
        });
        sorted.first().cloned()
    }

    /// Helper: select by least cost - extracted for testing.
    fn select_least_cost_impl(keys: &[ProviderKey]) -> Option<ProviderKey> {
        if keys.is_empty() {
            return None;
        }
        keys.iter()
            .min_by(|a, b| a.current_cost_usd.cmp(&b.current_cost_usd))
            .cloned()
    }

    #[test]
    fn test_select_fallback_by_priority() {
        let keys = vec![
            mock_key("pk_3", 100, 3, 0.0),
            mock_key("pk_1", 100, 1, 0.0),
            mock_key("pk_2", 100, 2, 0.0),
        ];

        // Fallback should select the key with lowest priority value
        let selected = select_fallback_impl(&keys);
        assert_eq!(selected.map(|k| k.id), Some("pk_1".to_string()));
    }

    #[test]
    fn test_select_least_cost() {
        let keys = vec![
            mock_key("pk_a", 100, 0, 50.0),
            mock_key("pk_b", 100, 0, 10.0),
            mock_key("pk_c", 100, 0, 30.0),
        ];

        let selected = select_least_cost_impl(&keys);
        assert_eq!(selected.map(|k| k.id), Some("pk_b".to_string()));
    }
}
