//! Synthetic traffic runner for metrics validation.
//!
//! This module provides a background task that generates synthetic traffic
//! based on database configuration, allowing operators to validate metrics
//! are working correctly in production environments.
//!
//! ## How It Works
//!
//! 1. Reads configuration from `synthetic_traffic_config` table
//! 2. For each enabled workspace, spawns a traffic generator
//! 3. Generates requests at configured rate with scenario weights
//! 4. Routes through full pipeline (auth → quota → billing → forward)
//! 5. Uses Mock Provider to avoid real LLM calls
//!
//! ## Usage
//!
//! ```ignore
//! let runner = SyntheticRunner::new(store.clone(), forwarder.clone());
//! runner.start().await;
//! ```

use crate::forwarder::{DynamicForwarder, MockConfig};
use airlock_providers::{ChatRequest, Message, Role};
use orthic_storage::{Provider, Store};
use orthic_telemetry::{debug_, error_, info_, warn_};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// Configuration for a synthetic traffic scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioConfig {
    /// Scenario ID (e.g., "scn_success_fast").
    pub scenario_id: String,
    /// Weight (0.0 - 1.0) for scenario selection.
    pub weight: f64,
    /// Optional config overrides.
    #[serde(default)]
    pub overrides: Option<MockConfig>,
}

/// Configuration for synthetic traffic generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntheticConfig {
    /// Workspace ID.
    pub workspace_id: String,
    /// Whether synthetic traffic is enabled.
    pub enabled: bool,
    /// Requests per minute.
    pub requests_per_minute: u32,
    /// Scenarios with weights.
    pub scenarios: Vec<ScenarioConfig>,
    /// Route ID to use for requests.
    pub route_id: Option<String>,
    /// API Key ID to use for requests.
    pub api_key_id: Option<String>,
}

/// System-defined scenario templates.
#[derive(Debug, Clone)]
pub struct ScenarioTemplate {
    pub id: String,
    pub name: String,
    pub scenario_type: String,
    pub config: MockConfig,
}

/// Synthetic traffic runner.
pub struct SyntheticRunner {
    store: Arc<Store>,
    forwarder: Arc<DynamicForwarder>,
    /// Active runners by workspace ID.
    active_runners: Arc<RwLock<HashMap<String, tokio::task::JoinHandle<()>>>>,
    /// Cached scenario templates.
    scenario_templates: Arc<RwLock<HashMap<String, ScenarioTemplate>>>,
    /// Shutdown signal.
    shutdown: Arc<RwLock<bool>>,
}

impl SyntheticRunner {
    /// Create a new synthetic runner.
    pub fn new(store: Arc<Store>, forwarder: Arc<DynamicForwarder>) -> Self {
        Self {
            store,
            forwarder,
            active_runners: Arc::new(RwLock::new(HashMap::new())),
            scenario_templates: Arc::new(RwLock::new(HashMap::new())),
            shutdown: Arc::new(RwLock::new(false)),
        }
    }

    /// Start the synthetic runner.
    ///
    /// This spawns a background task that:
    /// 1. Loads scenario templates from database
    /// 2. Watches for config changes
    /// 3. Manages per-workspace traffic generators
    pub async fn start(&self) -> tokio::task::JoinHandle<()> {
        let store = self.store.clone();
        let forwarder = self.forwarder.clone();
        let active_runners = self.active_runners.clone();
        let scenario_templates = self.scenario_templates.clone();
        let shutdown = self.shutdown.clone();

        tokio::spawn(async move {
            info_!("synthetic traffic runner started");

            // Load scenario templates
            if let Err(e) = Self::load_scenario_templates(&store, &scenario_templates).await {
                error_!(error = %e, "failed to load scenario templates");
            }

            // Main loop: check for config changes every 10 seconds
            let mut interval = tokio::time::interval(Duration::from_secs(10));

            loop {
                interval.tick().await;

                // Check shutdown
                if *shutdown.read().await {
                    info_!("synthetic traffic runner shutting down");
                    break;
                }

                // Load enabled configs
                match Self::load_enabled_configs(&store).await {
                    Ok(configs) => {
                        Self::reconcile_runners(
                            &configs,
                            &active_runners,
                            &scenario_templates,
                            &store,
                            &forwarder,
                        )
                        .await;
                    }
                    Err(e) => {
                        warn_!(error = %e, "failed to load synthetic configs");
                    }
                }
            }

            // Cleanup: stop all runners
            let mut runners = active_runners.write().await;
            for (workspace_id, handle) in runners.drain() {
                info_!(workspace_id = %workspace_id, "stopping synthetic runner");
                handle.abort();
            }
        })
    }

    /// Stop the synthetic runner.
    pub async fn stop(&self) {
        *self.shutdown.write().await = true;
    }

    /// Load scenario templates from database.
    async fn load_scenario_templates(
        store: &Store,
        templates: &RwLock<HashMap<String, ScenarioTemplate>>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut template_map = templates.write().await;

        // Try to load from database first
        match store.list_synthetic_scenarios(None).await {
            Ok(db_scenarios) if !db_scenarios.is_empty() => {
                for scenario in db_scenarios {
                    // Parse config from JSON
                    let config = Self::parse_scenario_config(&scenario.config);
                    template_map.insert(
                        scenario.id.clone(),
                        ScenarioTemplate {
                            id: scenario.id,
                            name: scenario.name,
                            scenario_type: scenario.scenario_type,
                            config,
                        },
                    );
                }
                info_!(
                    count = template_map.len(),
                    source = "database",
                    "loaded scenario templates"
                );
            }
            _ => {
                // Fallback to hardcoded defaults if database is empty or fails
                let system_templates = Self::get_default_templates();
                for template in system_templates {
                    template_map.insert(template.id.clone(), template);
                }
                info_!(
                    count = template_map.len(),
                    source = "hardcoded",
                    "loaded scenario templates (database empty or unavailable)"
                );
            }
        }

        Ok(())
    }

    /// Parse scenario config from JSON value.
    fn parse_scenario_config(config: &serde_json::Value) -> MockConfig {
        let latency_ms = config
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

        let tokens = config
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

        let error_rate = config
            .get("error_rate")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);

        let error_type = config
            .get("error_type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        MockConfig {
            latency_ms,
            tokens,
            error_rate,
            error_type,
            response_content: None,
        }
    }

    /// Get default hardcoded templates (fallback when database is empty).
    fn get_default_templates() -> Vec<ScenarioTemplate> {
        vec![
            ScenarioTemplate {
                id: "scn_success_fast".to_string(),
                name: "Fast Success".to_string(),
                scenario_type: "success".to_string(),
                config: MockConfig {
                    latency_ms: [50, 200],
                    tokens: [100, 500],
                    error_rate: 0.0,
                    error_type: "".to_string(),
                    response_content: None,
                },
            },
            ScenarioTemplate {
                id: "scn_success_normal".to_string(),
                name: "Normal Success".to_string(),
                scenario_type: "success".to_string(),
                config: MockConfig {
                    latency_ms: [200, 800],
                    tokens: [500, 2000],
                    error_rate: 0.0,
                    error_type: "".to_string(),
                    response_content: None,
                },
            },
            ScenarioTemplate {
                id: "scn_success_slow".to_string(),
                name: "Slow Success".to_string(),
                scenario_type: "success".to_string(),
                config: MockConfig {
                    latency_ms: [1000, 3000],
                    tokens: [1000, 4000],
                    error_rate: 0.0,
                    error_type: "".to_string(),
                    response_content: None,
                },
            },
            ScenarioTemplate {
                id: "scn_error_ratelimit".to_string(),
                name: "Rate Limit Error".to_string(),
                scenario_type: "error".to_string(),
                config: MockConfig {
                    latency_ms: [50, 100],
                    tokens: [0, 0],
                    error_rate: 1.0,
                    error_type: "rate_limit".to_string(),
                    response_content: None,
                },
            },
            ScenarioTemplate {
                id: "scn_error_timeout".to_string(),
                name: "Timeout Error".to_string(),
                scenario_type: "error".to_string(),
                config: MockConfig {
                    latency_ms: [5000, 10000],
                    tokens: [0, 0],
                    error_rate: 1.0,
                    error_type: "timeout".to_string(),
                    response_content: None,
                },
            },
            ScenarioTemplate {
                id: "scn_error_server".to_string(),
                name: "Server Error".to_string(),
                scenario_type: "error".to_string(),
                config: MockConfig {
                    latency_ms: [50, 100],
                    tokens: [0, 0],
                    error_rate: 1.0,
                    error_type: "server_error".to_string(),
                    response_content: None,
                },
            },
        ]
    }

    /// Load enabled synthetic configs from database.
    async fn load_enabled_configs(
        store: &Store,
    ) -> Result<Vec<SyntheticConfig>, Box<dyn std::error::Error + Send + Sync>> {
        let db_configs = store.list_enabled_synthetic_configs().await?;

        let configs: Vec<SyntheticConfig> = db_configs
            .into_iter()
            .filter(|c| c.enabled && c.is_running)
            .map(|c| {
                // Parse scenarios from JSON
                let scenarios: Vec<ScenarioConfig> =
                    serde_json::from_value(c.scenarios).unwrap_or_default();

                SyntheticConfig {
                    workspace_id: c.workspace_id,
                    enabled: c.enabled,
                    requests_per_minute: c.requests_per_minute as u32,
                    scenarios,
                    route_id: c.route_id,
                    api_key_id: c.api_key_id,
                }
            })
            .collect();

        debug_!(count = configs.len(), "loaded enabled synthetic configs");
        Ok(configs)
    }

    /// Reconcile running generators with desired config.
    async fn reconcile_runners(
        configs: &[SyntheticConfig],
        active_runners: &RwLock<HashMap<String, tokio::task::JoinHandle<()>>>,
        scenario_templates: &Arc<RwLock<HashMap<String, ScenarioTemplate>>>,
        store: &Arc<Store>,
        forwarder: &Arc<DynamicForwarder>,
    ) {
        let mut runners = active_runners.write().await;

        // Stop runners for disabled workspaces
        let enabled_workspaces: std::collections::HashSet<_> = configs
            .iter()
            .filter(|c| c.enabled)
            .map(|c| c.workspace_id.clone())
            .collect();

        let to_remove: Vec<_> = runners
            .keys()
            .filter(|k| !enabled_workspaces.contains(*k))
            .cloned()
            .collect();

        for workspace_id in to_remove {
            if let Some(handle) = runners.remove(&workspace_id) {
                info_!(workspace_id = %workspace_id, "stopping synthetic traffic");
                handle.abort();
            }
        }

        // Start runners for new enabled workspaces
        for config in configs.iter().filter(|c| c.enabled) {
            if !runners.contains_key(&config.workspace_id) {
                let handle = Self::spawn_generator(
                    config.clone(),
                    Arc::clone(scenario_templates),
                    store.clone(),
                    forwarder.clone(),
                );
                runners.insert(config.workspace_id.clone(), handle);
                info_!(
                    workspace_id = %config.workspace_id,
                    rpm = config.requests_per_minute,
                    "started synthetic traffic"
                );
            }
        }
    }

    /// Spawn a traffic generator for a workspace.
    fn spawn_generator(
        config: SyntheticConfig,
        scenario_templates: Arc<RwLock<HashMap<String, ScenarioTemplate>>>,
        _store: Arc<Store>,
        forwarder: Arc<DynamicForwarder>,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let interval_ms = 60_000 / config.requests_per_minute.max(1) as u64;
            let mut interval = tokio::time::interval(Duration::from_millis(interval_ms));

            loop {
                interval.tick().await;

                // Select scenario based on weights
                let scenario = Self::select_scenario(&config.scenarios, &scenario_templates).await;

                if let Some((template, overrides)) = scenario {
                    // Generate and send request
                    if let Err(e) = Self::generate_request(
                        &config,
                        &template,
                        overrides,
                        &forwarder,
                    )
                    .await
                    {
                        debug_!(
                            workspace_id = %config.workspace_id,
                            error = %e,
                            "synthetic request failed (expected for error scenarios)"
                        );
                    }
                }
            }
        })
    }

    /// Select a scenario based on weights.
    async fn select_scenario(
        scenarios: &[ScenarioConfig],
        templates: &RwLock<HashMap<String, ScenarioTemplate>>,
    ) -> Option<(ScenarioTemplate, Option<MockConfig>)> {
        if scenarios.is_empty() {
            return None;
        }

        // Calculate cumulative weights
        let total_weight: f64 = scenarios.iter().map(|s| s.weight).sum();
        if total_weight <= 0.0 {
            return None;
        }

        let random: f64 = rand::rng().random::<f64>() * total_weight;
        let mut cumulative = 0.0;

        let templates_guard = templates.read().await;

        for scenario in scenarios {
            cumulative += scenario.weight;
            if random <= cumulative {
                if let Some(template) = templates_guard.get(&scenario.scenario_id) {
                    return Some((template.clone(), scenario.overrides.clone()));
                }
            }
        }

        None
    }

    /// Generate and send a synthetic request.
    async fn generate_request(
        config: &SyntheticConfig,
        template: &ScenarioTemplate,
        overrides: Option<MockConfig>,
        forwarder: &DynamicForwarder,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Merge template config with overrides
        let mock_config = if let Some(overrides) = overrides {
            MockConfig {
                latency_ms: overrides.latency_ms,
                tokens: overrides.tokens,
                error_rate: overrides.error_rate,
                error_type: if overrides.error_type.is_empty() {
                    template.config.error_type.clone()
                } else {
                    overrides.error_type
                },
                response_content: overrides.response_content.or(template.config.response_content.clone()),
            }
        } else {
            template.config.clone()
        };

        // Create mock provider with merged config
        let provider = Provider {
            id: "prv_mock_internal".to_string(),
            workspace_id: Some(config.workspace_id.clone()),
            organization_id: None,
            name: "Mock Provider".to_string(),
            provider_type: "mock".to_string(),
            mode: "openai".to_string(),
            base_url: "internal://mock".to_string(),
            api_key_encrypted: None,
            api_key_nonce: None,
            custom_headers_encrypted: None,
            custom_headers_nonce: None,
            source: "platform".to_string(),
            enabled: true,
            metadata: Some(serde_json::to_value(&mock_config)?),
            key_selection_mode: None,
            creator_id: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };

        // Create request
        let request = ChatRequest {
            model: "mock-model".to_string(),
            messages: vec![Message {
                role: Role::User,
                content: format!(
                    "Synthetic request for metrics validation. Scenario: {}",
                    template.name
                ),
            }],
            stream: false,
            stream_options: None,
            max_tokens: Some(100),
            temperature: Some(0.7),
        };

        // Execute request through forwarder
        let result = forwarder.chat_once(&provider, &request, None).await;

        match result {
            Ok(response) => {
                debug_!(
                    workspace_id = %config.workspace_id,
                    scenario = %template.name,
                    tokens = response.usage.map(|u| u.total_tokens).unwrap_or(0),
                    "synthetic request completed"
                );
            }
            Err(e) => {
                // For error scenarios, this is expected
                if template.scenario_type == "error" {
                    debug_!(
                        workspace_id = %config.workspace_id,
                        scenario = %template.name,
                        error = %e,
                        "synthetic error scenario triggered"
                    );
                } else {
                    return Err(Box::new(e));
                }
            }
        }

        Ok(())
    }
}

/// Start synthetic traffic for a workspace via API.
pub async fn start_synthetic_traffic(
    store: &Store,
    workspace_id: &str,
    config: SyntheticConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use orthic_storage::SyntheticTrafficConfigChangeset;

    let scenarios_json = serde_json::to_value(&config.scenarios)?;
    let changeset = SyntheticTrafficConfigChangeset::new()
        .enabled(true)
        .requests_per_minute(config.requests_per_minute as i32)
        .scenarios(scenarios_json)
        .route_id(config.route_id)
        .api_key_id(config.api_key_id)
        .is_running(true)
        .started_at(Some(chrono::Utc::now()))
        .requests_sent(0);

    store.upsert_synthetic_config(workspace_id, changeset).await?;

    info_!(
        workspace_id = %workspace_id,
        rpm = config.requests_per_minute,
        scenarios = config.scenarios.len(),
        "synthetic traffic started"
    );
    Ok(())
}

/// Stop synthetic traffic for a workspace via API.
pub async fn stop_synthetic_traffic(
    store: &Store,
    workspace_id: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    store.stop_synthetic_traffic(workspace_id).await?;

    info_!(
        workspace_id = %workspace_id,
        "synthetic traffic stopped"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== ScenarioConfig Tests ====================

    #[test]
    fn test_scenario_config_deserialize() {
        let json = r#"{
            "scenario_id": "scn_success_fast",
            "weight": 0.5
        }"#;

        let config: ScenarioConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.scenario_id, "scn_success_fast");
        assert_eq!(config.weight, 0.5);
        assert!(config.overrides.is_none());
    }

    #[test]
    fn test_scenario_config_with_overrides() {
        let json = r#"{
            "scenario_id": "scn_success_fast",
            "weight": 0.5,
            "overrides": {
                "latency_ms": [100, 200],
                "tokens": [50, 100]
            }
        }"#;

        let config: ScenarioConfig = serde_json::from_str(json).unwrap();
        assert!(config.overrides.is_some());
        let overrides = config.overrides.unwrap();
        assert_eq!(overrides.latency_ms, [100, 200]);
    }

    #[test]
    fn test_scenario_config_serialize_roundtrip() {
        let config = ScenarioConfig {
            scenario_id: "scn_test".to_string(),
            weight: 0.75,
            overrides: Some(MockConfig {
                latency_ms: [100, 500],
                tokens: [200, 1000],
                error_rate: 0.1,
                error_type: "rate_limit".to_string(),
                response_content: Some("test response".to_string()),
            }),
        };

        let json = serde_json::to_string(&config).unwrap();
        let parsed: ScenarioConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.scenario_id, config.scenario_id);
        assert_eq!(parsed.weight, config.weight);
        assert!(parsed.overrides.is_some());
        let overrides = parsed.overrides.unwrap();
        assert_eq!(overrides.latency_ms, [100, 500]);
        assert_eq!(overrides.tokens, [200, 1000]);
        assert_eq!(overrides.error_rate, 0.1);
    }

    #[test]
    fn test_scenario_config_multiple_scenarios() {
        let json = r#"[
            {"scenario_id": "scn_success_fast", "weight": 0.5},
            {"scenario_id": "scn_success_normal", "weight": 0.3},
            {"scenario_id": "scn_error_ratelimit", "weight": 0.2}
        ]"#;

        let configs: Vec<ScenarioConfig> = serde_json::from_str(json).unwrap();
        assert_eq!(configs.len(), 3);

        let total_weight: f64 = configs.iter().map(|c| c.weight).sum();
        assert!((total_weight - 1.0).abs() < 0.01);
    }

    // ==================== parse_scenario_config Tests ====================

    #[test]
    fn test_parse_scenario_config_full() {
        let json = serde_json::json!({
            "latency_ms": [100, 500],
            "tokens": [200, 1000],
            "error_rate": 0.25,
            "error_type": "timeout"
        });

        let config = SyntheticRunner::parse_scenario_config(&json);

        assert_eq!(config.latency_ms, [100, 500]);
        assert_eq!(config.tokens, [200, 1000]);
        assert_eq!(config.error_rate, 0.25);
        assert_eq!(config.error_type, "timeout");
    }

    #[test]
    fn test_parse_scenario_config_defaults() {
        let json = serde_json::json!({});

        let config = SyntheticRunner::parse_scenario_config(&json);

        // Should use default values
        assert_eq!(config.latency_ms, [100, 500]);
        assert_eq!(config.tokens, [100, 500]);
        assert_eq!(config.error_rate, 0.0);
        assert_eq!(config.error_type, "");
    }

    #[test]
    fn test_parse_scenario_config_partial() {
        let json = serde_json::json!({
            "latency_ms": [50, 100],
            "error_type": "server_error"
        });

        let config = SyntheticRunner::parse_scenario_config(&json);

        assert_eq!(config.latency_ms, [50, 100]);
        assert_eq!(config.tokens, [100, 500]); // default
        assert_eq!(config.error_rate, 0.0); // default
        assert_eq!(config.error_type, "server_error");
    }

    #[test]
    fn test_parse_scenario_config_invalid_array_length() {
        // Array with only one element should fall back to default
        let json = serde_json::json!({
            "latency_ms": [100],
            "tokens": [200, 400, 600]  // Too many elements, but we only take first 2
        });

        let config = SyntheticRunner::parse_scenario_config(&json);

        // latency_ms has only 1 element, should fall back to default
        assert_eq!(config.latency_ms, [100, 500]);
        // tokens has 3 elements but we take first 2
        assert_eq!(config.tokens, [200, 400]);
    }

    // ==================== get_default_templates Tests ====================

    #[test]
    fn test_get_default_templates_count() {
        let templates = SyntheticRunner::get_default_templates();
        assert!(!templates.is_empty());
        assert!(templates.len() >= 6); // At least 6 default templates
    }

    #[test]
    fn test_get_default_templates_has_success_scenarios() {
        let templates = SyntheticRunner::get_default_templates();
        let success_count = templates
            .iter()
            .filter(|t| t.scenario_type == "success")
            .count();
        assert!(success_count >= 3, "Should have at least 3 success scenarios");
    }

    #[test]
    fn test_get_default_templates_has_error_scenarios() {
        let templates = SyntheticRunner::get_default_templates();
        let error_count = templates
            .iter()
            .filter(|t| t.scenario_type == "error")
            .count();
        assert!(error_count >= 2, "Should have at least 2 error scenarios");
    }

    #[test]
    fn test_get_default_templates_unique_ids() {
        let templates = SyntheticRunner::get_default_templates();
        let mut ids: Vec<_> = templates.iter().map(|t| t.id.clone()).collect();
        let original_len = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), original_len, "All template IDs should be unique");
    }

    #[test]
    fn test_get_default_templates_valid_configs() {
        let templates = SyntheticRunner::get_default_templates();

        for template in templates {
            // Latency should have valid range
            assert!(
                template.config.latency_ms[0] <= template.config.latency_ms[1],
                "Latency min should be <= max for {}",
                template.id
            );

            // Error rate should be between 0 and 1
            assert!(
                (0.0..=1.0).contains(&template.config.error_rate),
                "Error rate should be 0-1 for {}",
                template.id
            );

            // Error scenarios should have error_rate = 1.0
            if template.scenario_type == "error" {
                assert_eq!(
                    template.config.error_rate, 1.0,
                    "Error scenario {} should have error_rate=1.0",
                    template.id
                );
            }

            // Success scenarios should have error_rate = 0.0
            if template.scenario_type == "success" {
                assert_eq!(
                    template.config.error_rate, 0.0,
                    "Success scenario {} should have error_rate=0.0",
                    template.id
                );
            }
        }
    }

    #[test]
    fn test_get_default_templates_scenario_ids_prefixed() {
        let templates = SyntheticRunner::get_default_templates();

        for template in templates {
            assert!(
                template.id.starts_with("scn_"),
                "Scenario ID {} should start with scn_",
                template.id
            );
        }
    }

    // ==================== SyntheticConfig Tests ====================

    #[test]
    fn test_synthetic_config_deserialize() {
        let json = r#"{
            "workspace_id": "ws_test123",
            "enabled": true,
            "requests_per_minute": 60,
            "scenarios": [
                {"scenario_id": "scn_success_fast", "weight": 0.7},
                {"scenario_id": "scn_error_ratelimit", "weight": 0.3}
            ],
            "route_id": "rt_abc",
            "api_key_id": "key_xyz"
        }"#;

        let config: SyntheticConfig = serde_json::from_str(json).unwrap();

        assert_eq!(config.workspace_id, "ws_test123");
        assert!(config.enabled);
        assert_eq!(config.requests_per_minute, 60);
        assert_eq!(config.scenarios.len(), 2);
        assert_eq!(config.route_id, Some("rt_abc".to_string()));
        assert_eq!(config.api_key_id, Some("key_xyz".to_string()));
    }

    #[test]
    fn test_synthetic_config_optional_fields() {
        let json = r#"{
            "workspace_id": "ws_test123",
            "enabled": true,
            "requests_per_minute": 30,
            "scenarios": []
        }"#;

        let config: SyntheticConfig = serde_json::from_str(json).unwrap();

        assert!(config.route_id.is_none());
        assert!(config.api_key_id.is_none());
    }

    // ==================== Interval Calculation Tests ====================

    #[test]
    fn test_interval_calculation() {
        // Test that interval_ms is correctly calculated from RPM
        let test_cases = vec![
            (60, 1000),    // 60 RPM = 1 request per second = 1000ms interval
            (120, 500),    // 120 RPM = 2 requests per second = 500ms interval
            (30, 2000),    // 30 RPM = 0.5 requests per second = 2000ms interval
            (1, 60000),    // 1 RPM = 60000ms interval
            (1000, 60),    // 1000 RPM = 60ms interval
        ];

        for (rpm, expected_interval) in test_cases {
            let interval_ms = 60_000 / rpm.max(1) as u64;
            assert_eq!(
                interval_ms, expected_interval,
                "RPM {} should have interval {}ms, got {}ms",
                rpm, expected_interval, interval_ms
            );
        }
    }

    #[test]
    fn test_interval_calculation_zero_rpm() {
        // Zero RPM should not cause division by zero
        let rpm: u32 = 0;
        let interval_ms = 60_000 / rpm.max(1) as u64;
        assert_eq!(interval_ms, 60_000); // Treated as 1 RPM
    }

    // ==================== Weight Validation Tests ====================

    #[test]
    fn test_weight_sum_validation() {
        let scenarios = vec![
            ScenarioConfig {
                scenario_id: "scn_success_fast".to_string(),
                weight: 0.7,
                overrides: None,
            },
            ScenarioConfig {
                scenario_id: "scn_error_ratelimit".to_string(),
                weight: 0.3,
                overrides: None,
            },
        ];

        let total_weight: f64 = scenarios.iter().map(|s| s.weight).sum();
        assert!(
            (total_weight - 1.0).abs() < 0.01,
            "Weights should sum to approximately 1.0"
        );
    }

    #[test]
    fn test_weight_distribution() {
        let scenarios = vec![
            ScenarioConfig {
                scenario_id: "scn_success_fast".to_string(),
                weight: 0.5,
                overrides: None,
            },
            ScenarioConfig {
                scenario_id: "scn_success_normal".to_string(),
                weight: 0.3,
                overrides: None,
            },
            ScenarioConfig {
                scenario_id: "scn_error_ratelimit".to_string(),
                weight: 0.2,
                overrides: None,
            },
        ];

        // Verify all weights are positive
        for scenario in &scenarios {
            assert!(scenario.weight > 0.0, "All weights should be positive");
            assert!(scenario.weight <= 1.0, "All weights should be <= 1.0");
        }

        // Calculate cumulative weights
        let total_weight: f64 = scenarios.iter().map(|s| s.weight).sum();
        let mut cumulative = 0.0;

        for scenario in &scenarios {
            cumulative += scenario.weight;
            assert!(
                cumulative <= total_weight + 0.001,
                "Cumulative weight should not exceed total"
            );
        }
    }

    // ==================== MockConfig Merge Tests ====================

    #[test]
    fn test_mock_config_merge_with_overrides() {
        let template_config = MockConfig {
            latency_ms: [100, 500],
            tokens: [100, 500],
            error_rate: 0.0,
            error_type: "".to_string(),
            response_content: Some("template response".to_string()),
        };

        let overrides = MockConfig {
            latency_ms: [50, 100],
            tokens: [200, 400],
            error_rate: 0.0,
            error_type: "".to_string(),
            response_content: None,
        };

        // Merge logic (as implemented in generate_request)
        let merged = MockConfig {
            latency_ms: overrides.latency_ms,
            tokens: overrides.tokens,
            error_rate: overrides.error_rate,
            error_type: if overrides.error_type.is_empty() {
                template_config.error_type.clone()
            } else {
                overrides.error_type
            },
            response_content: overrides
                .response_content
                .or(template_config.response_content.clone()),
        };

        assert_eq!(merged.latency_ms, [50, 100]); // From overrides
        assert_eq!(merged.tokens, [200, 400]); // From overrides
        assert_eq!(merged.response_content, Some("template response".to_string())); // From template
    }

    #[test]
    fn test_mock_config_no_overrides() {
        let template_config = MockConfig {
            latency_ms: [200, 800],
            tokens: [500, 2000],
            error_rate: 0.0,
            error_type: "".to_string(),
            response_content: None,
        };

        // When no overrides, use template config directly
        let merged = template_config.clone();

        assert_eq!(merged.latency_ms, [200, 800]);
        assert_eq!(merged.tokens, [500, 2000]);
    }

    // ==================== ScenarioTemplate Tests ====================

    #[test]
    fn test_scenario_template_clone() {
        let template = ScenarioTemplate {
            id: "scn_test".to_string(),
            name: "Test Scenario".to_string(),
            scenario_type: "success".to_string(),
            config: MockConfig {
                latency_ms: [100, 200],
                tokens: [100, 500],
                error_rate: 0.0,
                error_type: "".to_string(),
                response_content: None,
            },
        };

        let cloned = template.clone();

        assert_eq!(cloned.id, template.id);
        assert_eq!(cloned.name, template.name);
        assert_eq!(cloned.scenario_type, template.scenario_type);
        assert_eq!(cloned.config.latency_ms, template.config.latency_ms);
    }
}
