//! Synthetic traffic worker.
//!
//! Background task that generates synthetic LLM requests for metrics validation and testing.
//! Reads configurations from the database and generates traffic according to the configured
//! scenarios and rate limits.

use orthic_storage::models::UsageRecordChangeset;
use orthic_storage::{Store, SyntheticTrafficConfig};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tokio::time::interval;

/// Statistics for a running synthetic traffic session.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionStats {
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub total_latency_ms: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub errors_by_type: HashMap<String, u64>,
}

/// Synthetic traffic worker that runs in the background.
pub struct SyntheticTrafficWorker {
    store: Store,
    running: Arc<AtomicBool>,
    /// Per-workspace session stats
    stats: Arc<RwLock<HashMap<String, SessionStats>>>,
}

impl SyntheticTrafficWorker {
    /// Create a new synthetic traffic worker.
    pub fn new(store: Store) -> Self {
        Self {
            store,
            running: Arc::new(AtomicBool::new(false)),
            stats: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Start the worker in a background task.
    /// Returns a handle that can be used to stop the worker.
    pub fn start(self: Arc<Self>) -> WorkerHandle {
        let running = self.running.clone();
        running.store(true, Ordering::SeqCst);

        let worker = self;
        tokio::spawn(async move {
            worker.run().await;
        });

        WorkerHandle { running }
    }

    /// Main worker loop.
    async fn run(&self) {
        orthic_telemetry::info_!("synthetic traffic worker started");

        // Check for running configs every 5 seconds
        let mut check_interval = interval(Duration::from_secs(5));

        while self.running.load(Ordering::SeqCst) {
            check_interval.tick().await;

            if let Err(e) = self.process_running_configs().await {
                orthic_telemetry::error_!(error = %e, "failed to process synthetic configs");
            }
        }

        orthic_telemetry::info_!("synthetic traffic worker stopped");
    }

    /// Run a single batch of synthetic traffic processing.
    /// Used by CronJob or standalone worker.
    pub async fn run_once(&self) -> anyhow::Result<()> {
        // Set running to true for the duration of this batch
        self.running.store(true, Ordering::SeqCst);
        orthic_telemetry::info_!("processing synthetic traffic batch");
        let result = self.process_running_configs().await;
        self.running.store(false, Ordering::SeqCst);
        result
    }

    /// Process all running synthetic traffic configurations.
    async fn process_running_configs(&self) -> anyhow::Result<()> {
        // Fetch all running configs
        let configs = self.store.list_running_synthetic_configs().await?;

        if configs.is_empty() {
            orthic_telemetry::debug_!("no running synthetic configs found");
            return Ok(());
        }

        orthic_telemetry::info_!(count = configs.len(), "found running synthetic configs");

        let mut handles = Vec::new();

        for config in configs {
            let worker = Arc::new(self.clone_inner());
            let config_clone = config.clone();

            // Spawn a task for each config to handle its traffic generation
            let handle = tokio::spawn(async move {
                if let Err(e) = worker.generate_traffic_batch(&config_clone).await {
                    orthic_telemetry::warn_!(
                        workspace_id = config_clone.workspace_id,
                        error = %e,
                        "failed to generate synthetic traffic batch"
                    );
                }
            });
            handles.push(handle);
        }

        // Wait for all tasks to complete
        for handle in handles {
            let _ = handle.await;
        }

        Ok(())
    }

    /// Clone inner state for spawning tasks.
    fn clone_inner(&self) -> Self {
        Self {
            store: self.store.clone(),
            running: self.running.clone(),
            stats: self.stats.clone(),
        }
    }

    /// Generate a batch of synthetic traffic for a given config.
    async fn generate_traffic_batch(&self, config: &SyntheticTrafficConfig) -> anyhow::Result<()> {
        // For CronJob mode (runs every minute), send the full minute's worth of requests
        // For embedded mode (runs every 5 seconds), send 5 seconds worth
        let requests_per_batch = config.requests_per_minute as u32;
        if requests_per_batch == 0 {
            return Ok(());
        }

        // Parse scenarios from config
        let scenarios: Vec<ScenarioConfig> =
            serde_json::from_value(config.scenarios.clone()).unwrap_or_default();

        if scenarios.is_empty() {
            return Ok(());
        }

        orthic_telemetry::info_!(
            workspace_id = config.workspace_id,
            requests_per_batch = requests_per_batch,
            "starting synthetic traffic batch"
        );

        // No delay between requests - generate as fast as possible
        // The simulated latency is just for metrics, not actual waiting
        let delay_between_requests = Duration::from_millis(0);

        let mut batch_stats = SessionStats::default();

        for _ in 0..requests_per_batch {
            if !self.running.load(Ordering::SeqCst) {
                break;
            }

            // Select a scenario based on weights
            let scenario = self.select_scenario(&scenarios);

            // Generate the synthetic request
            let result = self.execute_synthetic_request(scenario, config).await;

            // Update batch stats
            match result {
                Ok(req_stats) => {
                    batch_stats.total_requests += 1;
                    batch_stats.successful_requests += 1;
                    batch_stats.total_latency_ms += req_stats.latency_ms;
                    batch_stats.total_input_tokens += req_stats.input_tokens;
                    batch_stats.total_output_tokens += req_stats.output_tokens;
                }
                Err(e) => {
                    batch_stats.total_requests += 1;
                    batch_stats.failed_requests += 1;
                    let error_type = e.to_string();
                    *batch_stats.errors_by_type.entry(error_type).or_insert(0) += 1;
                }
            }

            // Wait before next request
            tokio::time::sleep(delay_between_requests).await;
        }

        // Update database with batch stats
        if batch_stats.total_requests > 0 {
            self.store
                .increment_synthetic_requests(
                    &config.workspace_id,
                    batch_stats.total_requests as i64,
                )
                .await?;

            // Update session stats
            let mut stats = self.stats.write().await;
            let session = stats
                .entry(config.workspace_id.clone())
                .or_insert_with(SessionStats::default);
            session.total_requests += batch_stats.total_requests;
            session.successful_requests += batch_stats.successful_requests;
            session.failed_requests += batch_stats.failed_requests;
            session.total_latency_ms += batch_stats.total_latency_ms;
            session.total_input_tokens += batch_stats.total_input_tokens;
            session.total_output_tokens += batch_stats.total_output_tokens;
            for (k, v) in batch_stats.errors_by_type {
                *session.errors_by_type.entry(k).or_insert(0) += v;
            }

            // Save stats to database
            let stats_json = serde_json::to_value(session.clone())?;
            self.store
                .update_synthetic_stats(&config.workspace_id, stats_json)
                .await?;
        }

        orthic_telemetry::debug_!(
            workspace_id = config.workspace_id,
            requests = batch_stats.total_requests,
            successful = batch_stats.successful_requests,
            failed = batch_stats.failed_requests,
            "synthetic traffic batch completed"
        );

        Ok(())
    }

    /// Select a scenario based on configured weights.
    fn select_scenario<'a>(&self, scenarios: &'a [ScenarioConfig]) -> &'a ScenarioConfig {
        let mut rng = rand::thread_rng();
        let roll: f64 = rng.gen();

        let mut cumulative = 0.0;
        for scenario in scenarios {
            cumulative += scenario.weight;
            if roll < cumulative {
                return scenario;
            }
        }

        // Fallback to first scenario
        &scenarios[0]
    }

    /// Execute a single synthetic request.
    async fn execute_synthetic_request(
        &self,
        scenario: &ScenarioConfig,
        config: &SyntheticTrafficConfig,
    ) -> anyhow::Result<RequestStats> {
        let start = Instant::now();

        // Look up scenario template from database or use defaults
        let template = self
            .store
            .get_synthetic_scenario(&scenario.scenario_id)
            .await?;

        let (latency_range, tokens_range, error_rate, error_type) = match template {
            Some(t) => {
                let cfg = t.config;
                let latency = cfg
                    .get("latency_ms")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| {
                        if arr.len() >= 2 {
                            Some([
                                arr[0].as_u64().unwrap_or(100),
                                arr[1].as_u64().unwrap_or(500),
                            ])
                        } else {
                            None
                        }
                    })
                    .unwrap_or([100, 500]);

                let tokens = cfg
                    .get("tokens")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| {
                        if arr.len() >= 2 {
                            Some([
                                arr[0].as_u64().unwrap_or(100) as u32,
                                arr[1].as_u64().unwrap_or(500) as u32,
                            ])
                        } else {
                            None
                        }
                    })
                    .unwrap_or([100, 500]);

                let error_rate = cfg
                    .get("error_rate")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let error_type = cfg
                    .get("error_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                (latency, tokens, error_rate, error_type)
            }
            None => {
                // Default values for unknown scenarios
                ([100u64, 500u64], [100u32, 500u32], 0.0, String::new())
            }
        };

        // Apply scenario overrides if present
        let latency_range = scenario
            .overrides
            .as_ref()
            .and_then(|o| o.latency_ms)
            .unwrap_or(latency_range);
        let tokens_range = scenario
            .overrides
            .as_ref()
            .and_then(|o| o.tokens)
            .unwrap_or(tokens_range);

        // Generate all random values before any await to avoid Send issues
        let (latency_ms, should_error, input_tokens, output_tokens) = {
            let mut rng = rand::thread_rng();
            let latency_ms = rng.gen_range(latency_range[0]..=latency_range[1]);
            let should_error = error_rate > 0.0 && rng.gen::<f64>() < error_rate;
            let input_tokens = rng.gen_range(tokens_range[0] / 10..=tokens_range[0] / 5) as u64;
            let output_tokens = rng.gen_range(tokens_range[0]..=tokens_range[1]) as u64;
            (latency_ms, should_error, input_tokens, output_tokens)
        };

        // Use generated latency for metrics (no actual sleep - we want fast generation)
        let elapsed_ms = latency_ms;
        let _ = start; // suppress unused warning

        // Use configured route/api_key or synthetic defaults
        let api_key_id = config
            .api_key_id
            .clone()
            .unwrap_or_else(|| "synthetic_key".to_string());
        let route_id = config
            .route_id
            .clone()
            .unwrap_or_else(|| "synthetic_route".to_string());

        // Check if this should be an error
        if should_error {
            // Record error metrics via Prometheus
            let labels = orthic_telemetry::metrics::RequestLabels {
                org_id: "synthetic",
                workspace_id: &config.workspace_id,
                route_id: &route_id,
                provider: "synthetic_provider",
                model: "synthetic-model",
                status: "error",
                error_type: &error_type,
                streaming: false,
                end_user: "",
            };
            orthic_telemetry::metrics::record_request(&labels);
            orthic_telemetry::metrics::record_request_duration(&labels, elapsed_ms as f64 / 1000.0);

            // Write error usage record to database
            let usage = UsageRecordChangeset::new()
                .api_key_id(api_key_id.clone())
                .route_id(route_id.clone())
                .provider_id("synthetic_provider")
                .workspace_id(&config.workspace_id)
                .model("synthetic-model")
                .input_tokens(input_tokens as i32)
                .output_tokens(0)
                .total_tokens(input_tokens as i32)
                .latency_ms(Some(elapsed_ms as i32))
                .status("error")
                .error_code(Some(error_type.clone()))
                .provider_cost(Some(0))
                .service_fee(Some(0))
                .total_cost(Some(0))
                .is_byok(Some(false))
                .is_synthetic(Some(true))
                .cache_hit(Some(false));

            if let Err(e) = self.store.record_usage(usage).await {
                orthic_telemetry::warn_!(error = %e, "failed to record synthetic error usage");
            }

            orthic_telemetry::debug_!(
                workspace_id = config.workspace_id,
                scenario_id = scenario.scenario_id,
                error_type = error_type,
                latency_ms = elapsed_ms,
                "synthetic request (error)"
            );

            return Err(anyhow::anyhow!("simulated error: {}", error_type));
        }

        // Record success metrics via Prometheus
        let labels = orthic_telemetry::metrics::RequestLabels {
            org_id: "synthetic",
            workspace_id: &config.workspace_id,
            route_id: &route_id,
            provider: "synthetic_provider",
            model: "synthetic-model",
            status: "success",
            error_type: "none",
            streaming: false,
            end_user: "",
        };
        orthic_telemetry::metrics::record_request(&labels);
        orthic_telemetry::metrics::record_request_duration(&labels, elapsed_ms as f64 / 1000.0);
        orthic_telemetry::metrics::record_tokens(
            &labels,
            input_tokens as u32,
            output_tokens as u32,
        );

        // Write success usage record to database
        let usage = UsageRecordChangeset::new()
            .api_key_id(api_key_id)
            .route_id(route_id)
            .provider_id("synthetic_provider")
            .workspace_id(&config.workspace_id)
            .model("synthetic-model")
            .input_tokens(input_tokens as i32)
            .output_tokens(output_tokens as i32)
            .total_tokens((input_tokens + output_tokens) as i32)
            .latency_ms(Some(elapsed_ms as i32))
            .status("success")
            .error_code(None)
            .provider_cost(Some(0))
            .service_fee(Some(0))
            .total_cost(Some(0))
            .is_byok(Some(false))
            .is_synthetic(Some(true))
            .cache_hit(Some(false));

        if let Err(e) = self.store.record_usage(usage).await {
            orthic_telemetry::warn_!(error = %e, "failed to record synthetic success usage");
        }

        orthic_telemetry::debug_!(
            workspace_id = config.workspace_id,
            scenario_id = scenario.scenario_id,
            latency_ms = elapsed_ms,
            input_tokens = input_tokens,
            output_tokens = output_tokens,
            "synthetic request (success)"
        );

        Ok(RequestStats {
            latency_ms: elapsed_ms,
            input_tokens,
            output_tokens,
        })
    }
}

/// Handle to control the worker.
pub struct WorkerHandle {
    running: Arc<AtomicBool>,
}

impl WorkerHandle {
    /// Stop the worker gracefully.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

/// Stats for a single request.
struct RequestStats {
    latency_ms: u64,
    input_tokens: u64,
    output_tokens: u64,
}

/// Scenario configuration from database.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ScenarioConfig {
    scenario_id: String,
    weight: f64,
    #[serde(default)]
    overrides: Option<ScenarioOverrides>,
}

/// Optional overrides for a scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ScenarioOverrides {
    latency_ms: Option<[u64; 2]>,
    tokens: Option<[u32; 2]>,
}
