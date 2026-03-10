//! Smart routing engine.
//!
//! Tracks per-provider performance metrics using exponential moving averages
//! and selects optimal targets based on cost, latency, and quality goals.
//!
//! Metrics are updated atomically for lock-free concurrent access.
//! EMA alpha = 0.1 smooths over ~10 samples, balancing responsiveness and stability.

use dashmap::DashMap;
use orthic_route_protocol::{RoutingTarget, SmartConstraints, SmartOptimizeFor};
use orthic_telemetry::debug_;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// EMA smoothing factor. 0.1 = smooth over ~10 samples.
const EMA_ALPHA: f64 = 0.1;

/// Requests below this threshold get an exploration bonus.
const COLD_START_THRESHOLD: u64 = 10;

/// Exploration bonus added to scores for cold-start providers (0..1 scale).
const EXPLORATION_BONUS: f64 = 0.15;

/// Tracks per-provider performance metrics using exponential moving averages.
pub struct ProviderMetrics {
    /// Key: "provider:model" -> metrics
    metrics: DashMap<String, ModelMetrics>,
}

/// Running metrics for a specific provider+model combination.
pub struct ModelMetrics {
    /// EMA of latency in milliseconds.
    avg_latency_ms: AtomicU64,
    /// EMA of cost per 1K tokens (micro_cents).
    avg_cost_per_1k: AtomicU64,
    /// Total requests processed.
    total_requests: AtomicU64,
    /// Success count in current window.
    success_count: AtomicU64,
    /// Failure count in current window.
    failure_count: AtomicU64,
    /// Last update time.
    last_updated: parking_lot::Mutex<Instant>,
}

/// Point-in-time snapshot of provider metrics.
#[derive(Debug, Clone)]
pub struct MetricsSnapshot {
    pub avg_latency_ms: u64,
    pub avg_cost_per_1k: u64,
    pub error_rate_pct: f64,
    pub total_requests: u64,
}

impl ModelMetrics {
    fn new() -> Self {
        Self {
            avg_latency_ms: AtomicU64::new(0),
            avg_cost_per_1k: AtomicU64::new(0),
            total_requests: AtomicU64::new(0),
            success_count: AtomicU64::new(0),
            failure_count: AtomicU64::new(0),
            last_updated: parking_lot::Mutex::new(Instant::now()),
        }
    }

    /// Take a point-in-time snapshot of this model's metrics.
    ///
    /// Note: Each field is loaded with a separate Relaxed atomic load, so the
    /// snapshot may reflect values from slightly different points in time
    /// (e.g., success_count from before an update and failure_count from after).
    /// This approximation is acceptable for routing heuristics where exact
    /// consistency is not required.
    fn snapshot(&self) -> MetricsSnapshot {
        let success = self.success_count.load(Ordering::Relaxed);
        let failure = self.failure_count.load(Ordering::Relaxed);
        let total = success + failure;
        let error_rate_pct = if total > 0 {
            (failure as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        MetricsSnapshot {
            avg_latency_ms: self.avg_latency_ms.load(Ordering::Relaxed),
            avg_cost_per_1k: self.avg_cost_per_1k.load(Ordering::Relaxed),
            error_rate_pct,
            total_requests: self.total_requests.load(Ordering::Relaxed),
        }
    }

    /// Update EMA for a u64 atomic using a compare-and-swap loop.
    ///
    /// CAS loop prevents lost updates when multiple threads record metrics
    /// concurrently (e.g., parallel requests completing at the same time).
    /// Relaxed ordering is sufficient: EMA is a heuristic and brief
    /// inconsistency is acceptable for routing decisions.
    fn update_ema(atomic: &AtomicU64, new_value: u64) {
        loop {
            let current = atomic.load(Ordering::Relaxed);
            let updated = if current == 0 {
                new_value
            } else {
                let ema = (1.0 - EMA_ALPHA) * (current as f64) + EMA_ALPHA * (new_value as f64);
                ema as u64
            };
            match atomic.compare_exchange_weak(
                current,
                updated,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(_) => continue,
            }
        }
    }
}

/// Build the DashMap key for a provider+model pair.
fn metrics_key(provider: &str, model: &str) -> String {
    format!("{}:{}", provider, model)
}

impl ProviderMetrics {
    pub fn new() -> Self {
        Self {
            metrics: DashMap::new(),
        }
    }

    /// Record a successful request with its metrics.
    pub fn record_success(
        &self,
        provider: &str,
        model: &str,
        latency_ms: u64,
        cost_micro_cents: i64,
        tokens: i32,
    ) {
        let key = metrics_key(provider, model);
        let entry = self.metrics.entry(key).or_insert_with(ModelMetrics::new);

        ModelMetrics::update_ema(&entry.avg_latency_ms, latency_ms);

        // Cost per 1K tokens: normalize total cost by actual token count.
        // If tokens <= 0 (unknown), fall back to raw cost as approximation.
        // Divides first to avoid overflow: (cost / tokens) * 1000.
        let abs_cost = cost_micro_cents.unsigned_abs();
        let cost_per_1k = if tokens > 0 {
            (abs_cost / (tokens as u64)).saturating_mul(1000)
        } else {
            abs_cost
        };
        ModelMetrics::update_ema(&entry.avg_cost_per_1k, cost_per_1k);

        entry.total_requests.fetch_add(1, Ordering::Relaxed);
        entry.success_count.fetch_add(1, Ordering::Relaxed);
        *entry.last_updated.lock() = Instant::now();
    }

    /// Record a failed request.
    pub fn record_failure(&self, provider: &str, model: &str, latency_ms: u64) {
        let key = metrics_key(provider, model);
        let entry = self.metrics.entry(key).or_insert_with(ModelMetrics::new);

        ModelMetrics::update_ema(&entry.avg_latency_ms, latency_ms);
        entry.total_requests.fetch_add(1, Ordering::Relaxed);
        entry.failure_count.fetch_add(1, Ordering::Relaxed);
        *entry.last_updated.lock() = Instant::now();
    }

    /// Get current metrics snapshot for a provider+model.
    pub fn get_metrics(&self, provider: &str, model: &str) -> Option<MetricsSnapshot> {
        let key = metrics_key(provider, model);
        self.metrics.get(&key).map(|entry| entry.snapshot())
    }

    /// Select the best target index based on optimization goal and constraints.
    ///
    /// Returns None if no targets are available or all are filtered by constraints.
    pub fn select_best(
        &self,
        targets: &[RoutingTarget],
        optimize_for: SmartOptimizeFor,
        constraints: Option<&SmartConstraints>,
    ) -> Option<usize> {
        if targets.is_empty() {
            return None;
        }

        // Collect snapshots and filter by constraints
        let candidates: Vec<(usize, Option<MetricsSnapshot>)> = targets
            .iter()
            .enumerate()
            .filter(|(_, t)| self.passes_constraints(t, constraints))
            .map(|(i, t)| {
                let snap = self.get_metrics(&t.provider_id, &t.model);
                (i, snap)
            })
            .collect();

        if candidates.is_empty() {
            return None;
        }

        // If all candidates are cold (no metrics), use round-robin via index 0
        let all_cold = candidates.iter().all(|(_, s)| s.is_none());
        if all_cold {
            return Some(candidates[0].0);
        }

        // Score each candidate and pick the best
        let mut best_idx = candidates[0].0;
        let mut best_score = f64::NEG_INFINITY;

        for (idx, snap) in &candidates {
            let score = self.score(snap.as_ref(), optimize_for);
            if score > best_score {
                best_score = score;
                best_idx = *idx;
            }
        }

        debug_!(
            selected_idx = best_idx,
            score = %best_score,
            optimize_for = ?optimize_for,
            candidates = candidates.len(),
            "smart routing: target selected"
        );

        Some(best_idx)
    }

    /// Check if a target passes the configured constraints.
    fn passes_constraints(
        &self,
        target: &RoutingTarget,
        constraints: Option<&SmartConstraints>,
    ) -> bool {
        let constraints = match constraints {
            Some(c) => c,
            None => return true,
        };

        let snap = match self.get_metrics(&target.provider_id, &target.model) {
            Some(s) => s,
            // No data yet -- don't filter out cold-start providers
            None => return true,
        };

        if let Some(max_latency) = constraints.max_latency_ms {
            if snap.avg_latency_ms > max_latency as u64 {
                return false;
            }
        }

        if let Some(max_cost) = constraints.max_cost_per_1k {
            if !max_cost.is_finite() || max_cost < 0.0 {
                return false;
            }
            // max_cost is in USD, avg_cost_per_1k is in micro_cents
            // 1 USD = 100_000_000 micro_cents
            let max_micro_cents = (max_cost * 100_000_000.0) as u64;
            if snap.avg_cost_per_1k > max_micro_cents {
                return false;
            }
        }

        true
    }

    /// Score a target. Higher is better.
    ///
    /// Normalizes each dimension to 0..1 and applies weights based on optimization goal.
    /// Cold-start providers get an exploration bonus.
    fn score(&self, snap: Option<&MetricsSnapshot>, optimize_for: SmartOptimizeFor) -> f64 {
        let snap = match snap {
            Some(s) => s,
            // Cold start: give exploration bonus to gather data
            None => return EXPLORATION_BONUS,
        };

        // Normalize dimensions to 0..1 where 1 = best
        // Latency: lower is better. Map 0-10000ms to 1..0
        let latency_score = 1.0 - (snap.avg_latency_ms as f64 / 10_000.0).min(1.0);

        // Cost: lower is better. Map 0-10_000_000 micro_cents to 1..0
        let cost_score = 1.0 - (snap.avg_cost_per_1k as f64 / 10_000_000.0).min(1.0);

        // Quality: lower error rate is better. Map 0-100% to 1..0
        let quality_score = 1.0 - (snap.error_rate_pct / 100.0).min(1.0);

        // Cold start exploration bonus
        let exploration = if snap.total_requests < COLD_START_THRESHOLD {
            EXPLORATION_BONUS * (1.0 - snap.total_requests as f64 / COLD_START_THRESHOLD as f64)
        } else {
            0.0
        };

        let base_score = match optimize_for {
            SmartOptimizeFor::Cost => cost_score,
            SmartOptimizeFor::Latency => latency_score,
            SmartOptimizeFor::Quality => quality_score,
            SmartOptimizeFor::Balanced => {
                0.4 * latency_score + 0.3 * cost_score + 0.3 * quality_score
            }
        };

        base_score + exploration
    }
}

impl Default for ProviderMetrics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_target(provider: &str, model: &str) -> RoutingTarget {
        RoutingTarget {
            provider_id: provider.to_string(),
            model: model.to_string(),
            weight: None,
            priority: None,
        }
    }

    #[test]
    fn test_record_success_updates_metrics() {
        let pm = ProviderMetrics::new();

        pm.record_success("openai", "gpt-4", 200, 5000, 100);
        let snap = pm.get_metrics("openai", "gpt-4").unwrap();
        assert_eq!(snap.avg_latency_ms, 200);
        assert_eq!(snap.total_requests, 1);
        assert!((snap.error_rate_pct - 0.0).abs() < f64::EPSILON);

        // Second sample should update EMA
        pm.record_success("openai", "gpt-4", 400, 3000, 150);
        let snap = pm.get_metrics("openai", "gpt-4").unwrap();
        // EMA: 0.9 * 200 + 0.1 * 400 = 220
        assert_eq!(snap.avg_latency_ms, 220);
        assert_eq!(snap.total_requests, 2);
    }

    #[test]
    fn test_record_failure_increases_error_rate() {
        let pm = ProviderMetrics::new();

        // 1 success, 1 failure = 50% error rate
        pm.record_success("openai", "gpt-4", 200, 5000, 100);
        pm.record_failure("openai", "gpt-4", 5000);

        let snap = pm.get_metrics("openai", "gpt-4").unwrap();
        assert!((snap.error_rate_pct - 50.0).abs() < f64::EPSILON);
        assert_eq!(snap.total_requests, 2);
    }

    #[test]
    fn test_select_best_cost() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("expensive", "gpt-4"),
            make_target("cheap", "gpt-3.5"),
        ];

        // Make "expensive" high cost, "cheap" low cost. Need enough samples to pass cold start.
        for _ in 0..15 {
            pm.record_success("expensive", "gpt-4", 100, 9_000_000, 100);
            pm.record_success("cheap", "gpt-3.5", 100, 1_000, 100);
        }

        let best = pm
            .select_best(&targets, SmartOptimizeFor::Cost, None)
            .unwrap();
        assert_eq!(best, 1, "should pick cheaper provider");
    }

    #[test]
    fn test_select_best_latency() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("slow", "model-a"),
            make_target("fast", "model-b"),
        ];

        for _ in 0..15 {
            pm.record_success("slow", "model-a", 5000, 1000, 100);
            pm.record_success("fast", "model-b", 50, 1000, 100);
        }

        let best = pm
            .select_best(&targets, SmartOptimizeFor::Latency, None)
            .unwrap();
        assert_eq!(best, 1, "should pick faster provider");
    }

    #[test]
    fn test_select_best_quality() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("unreliable", "model-a"),
            make_target("reliable", "model-b"),
        ];

        // unreliable: 50% error rate
        for _ in 0..10 {
            pm.record_success("unreliable", "model-a", 100, 1000, 100);
            pm.record_failure("unreliable", "model-a", 100);
        }
        // reliable: 0% error rate
        for _ in 0..20 {
            pm.record_success("reliable", "model-b", 100, 1000, 100);
        }

        let best = pm
            .select_best(&targets, SmartOptimizeFor::Quality, None)
            .unwrap();
        assert_eq!(best, 1, "should pick more reliable provider");
    }

    #[test]
    fn test_select_best_balanced() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("balanced-a", "model-a"),
            make_target("balanced-b", "model-b"),
        ];

        // A: medium latency, low cost, low errors
        for _ in 0..15 {
            pm.record_success("balanced-a", "model-a", 500, 1000, 100);
        }
        // B: low latency, high cost, some errors
        for _ in 0..12 {
            pm.record_success("balanced-b", "model-b", 50, 8_000_000, 100);
        }
        for _ in 0..3 {
            pm.record_failure("balanced-b", "model-b", 50);
        }

        let best = pm
            .select_best(&targets, SmartOptimizeFor::Balanced, None)
            .unwrap();
        // A should win: better cost + quality outweighs worse latency
        assert_eq!(best, 0, "balanced should favor overall best");
    }

    #[test]
    fn test_constraints_filter() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("slow-provider", "model-a"),
            make_target("fast-provider", "model-b"),
        ];

        for _ in 0..15 {
            pm.record_success("slow-provider", "model-a", 5000, 1000, 100);
            pm.record_success("fast-provider", "model-b", 100, 1000, 100);
        }

        let constraints = SmartConstraints {
            max_latency_ms: Some(2000),
            max_cost_per_1k: None,
        };

        let best = pm
            .select_best(&targets, SmartOptimizeFor::Latency, Some(&constraints))
            .unwrap();
        // slow-provider (5000ms) exceeds 2000ms constraint, only fast-provider remains
        assert_eq!(best, 1, "should exclude slow provider");
    }

    #[test]
    fn test_constraints_filter_all() {
        let pm = ProviderMetrics::new();
        let targets = vec![make_target("slow", "model-a")];

        for _ in 0..15 {
            pm.record_success("slow", "model-a", 5000, 1000, 100);
        }

        let constraints = SmartConstraints {
            max_latency_ms: Some(100),
            max_cost_per_1k: None,
        };

        let result = pm.select_best(&targets, SmartOptimizeFor::Latency, Some(&constraints));
        assert!(result.is_none(), "should return None when all filtered");
    }

    #[test]
    fn test_cold_start_exploration() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("established", "model-a"),
            make_target("new-provider", "model-b"),
        ];

        // established: many requests, mediocre performance
        for _ in 0..50 {
            pm.record_success("established", "model-a", 3000, 5_000_000, 100);
        }
        // new-provider: no data at all (completely cold)

        let best = pm
            .select_best(&targets, SmartOptimizeFor::Latency, None)
            .unwrap();
        // new-provider has no data, gets exploration bonus (0.15)
        // established has latency_score = 1.0 - 3000/10000 = 0.7, no exploration bonus
        // So established (0.7) should beat new-provider (0.15)
        assert_eq!(
            best, 0,
            "established provider should still win over cold start with mediocre perf"
        );

        // But if established is terrible, cold start should win
        let pm2 = ProviderMetrics::new();
        for _ in 0..50 {
            pm2.record_success("established", "model-a", 9500, 9_000_000, 100);
        }

        let best2 = pm2
            .select_best(&targets, SmartOptimizeFor::Latency, None)
            .unwrap();
        // established: latency_score = 1.0 - 9500/10000 = 0.05
        // new-provider: exploration bonus = 0.15
        assert_eq!(
            best2, 1,
            "cold start provider should beat terrible established"
        );
    }

    #[test]
    fn test_empty_targets_returns_none() {
        let pm = ProviderMetrics::new();
        let targets: Vec<RoutingTarget> = vec![];

        let result = pm.select_best(&targets, SmartOptimizeFor::Cost, None);
        assert!(result.is_none());
    }

    #[test]
    fn test_all_cold_returns_first_candidate() {
        let pm = ProviderMetrics::new();
        let targets = vec![
            make_target("provider-a", "model-a"),
            make_target("provider-b", "model-b"),
        ];

        // No metrics recorded for any target
        let best = pm
            .select_best(&targets, SmartOptimizeFor::Cost, None)
            .unwrap();
        assert_eq!(best, 0, "all cold should return first candidate");
    }

    #[test]
    fn test_metrics_key_isolation() {
        let pm = ProviderMetrics::new();

        pm.record_success("openai", "gpt-4", 200, 5000, 100);
        pm.record_success("openai", "gpt-3.5", 50, 1000, 50);

        let snap_4 = pm.get_metrics("openai", "gpt-4").unwrap();
        let snap_35 = pm.get_metrics("openai", "gpt-3.5").unwrap();

        assert_eq!(snap_4.avg_latency_ms, 200);
        assert_eq!(snap_35.avg_latency_ms, 50);
    }

    #[test]
    fn test_nonexistent_metrics_returns_none() {
        let pm = ProviderMetrics::new();
        assert!(pm.get_metrics("nonexistent", "model").is_none());
    }

    #[test]
    fn test_record_success_overflow_cost() {
        let pm = ProviderMetrics::new();
        // i64::MAX as cost_micro_cents: divides first to avoid overflow
        pm.record_success("test", "model", 100, i64::MAX, 1000);
        let snap = pm.get_metrics("test", "model").unwrap();
        // Should not panic; cost_per_1k = (abs / tokens) * 1000
        assert!(snap.avg_cost_per_1k > 0);
    }

    #[test]
    fn test_record_success_zero_tokens_uses_raw_cost() {
        let pm = ProviderMetrics::new();
        // tokens=0 means we can't normalize, should use raw abs_cost
        pm.record_success("test", "model", 100, 5000, 0);
        let snap = pm.get_metrics("test", "model").unwrap();
        assert_eq!(snap.avg_cost_per_1k, 5000);
    }

    // ── Concurrent CAS tests ──

    #[test]
    fn test_ema_concurrent_no_lost_updates() {
        use std::sync::Arc;
        use std::thread;

        let pm = Arc::new(ProviderMetrics::new());
        let num_threads = 8;
        let samples_per_thread = 100;

        // Spawn N threads, each recording samples concurrently
        let handles: Vec<_> = (0..num_threads)
            .map(|i| {
                let pm = Arc::clone(&pm);
                thread::spawn(move || {
                    for j in 0..samples_per_thread {
                        let latency = 100 + (i * 10 + j % 10) as u64;
                        pm.record_success("concurrent", "model", latency, 1000, 100);
                    }
                })
            })
            .collect();

        for h in handles {
            h.join().unwrap();
        }

        let snap = pm.get_metrics("concurrent", "model").unwrap();
        // Total requests must equal num_threads * samples_per_thread (no lost increments)
        assert_eq!(
            snap.total_requests,
            (num_threads * samples_per_thread) as u64,
            "lost request counts under concurrent access"
        );
        // EMA should be in a reasonable range (100-200ms range given our inputs)
        assert!(snap.avg_latency_ms > 0, "EMA should be non-zero");
        assert!(snap.avg_latency_ms < 300, "EMA should be in expected range");
    }

    #[test]
    fn test_ema_concurrent_failures_counted() {
        use std::sync::Arc;
        use std::thread;

        let pm = Arc::new(ProviderMetrics::new());

        // 4 threads recording successes, 4 threads recording failures
        let mut handles = Vec::new();
        for _ in 0..4 {
            let pm = Arc::clone(&pm);
            handles.push(thread::spawn(move || {
                for _ in 0..50 {
                    pm.record_success("mixed", "model", 200, 1000, 100);
                }
            }));
        }
        for _ in 0..4 {
            let pm = Arc::clone(&pm);
            handles.push(thread::spawn(move || {
                for _ in 0..50 {
                    pm.record_failure("mixed", "model", 5000);
                }
            }));
        }

        for h in handles {
            h.join().unwrap();
        }

        let snap = pm.get_metrics("mixed", "model").unwrap();
        assert_eq!(
            snap.total_requests, 400,
            "total = 200 success + 200 failure"
        );
        // Error rate should be ~50%
        assert!(
            (snap.error_rate_pct - 50.0).abs() < 1.0,
            "error rate should be ~50%, got {}",
            snap.error_rate_pct
        );
    }

    #[test]
    fn test_update_ema_deterministic() {
        // Verify EMA formula: new = (1 - alpha) * current + alpha * sample
        let pm = ProviderMetrics::new();

        pm.record_success("det", "m", 1000, 0, 0);
        let snap = pm.get_metrics("det", "m").unwrap();
        assert_eq!(snap.avg_latency_ms, 1000, "first sample = raw value");

        pm.record_success("det", "m", 500, 0, 0);
        let snap = pm.get_metrics("det", "m").unwrap();
        // EMA = 0.9 * 1000 + 0.1 * 500 = 950
        assert_eq!(snap.avg_latency_ms, 950, "second sample should apply EMA");

        pm.record_success("det", "m", 200, 0, 0);
        let snap = pm.get_metrics("det", "m").unwrap();
        // EMA = 0.9 * 950 + 0.1 * 200 = 875
        assert_eq!(snap.avg_latency_ms, 875, "third sample EMA");
    }
}
