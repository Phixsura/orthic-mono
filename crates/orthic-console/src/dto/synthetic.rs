//! Synthetic traffic DTOs.
//!
//! Request/response types for synthetic traffic management API.

use serde::{Deserialize, Serialize};

/// Scenario configuration for synthetic traffic.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScenarioConfigDto {
    /// Scenario ID (e.g., "scn_success_fast").
    pub scenario_id: String,
    /// Weight (0.0 - 1.0) for scenario selection.
    pub weight: f64,
    /// Optional config overrides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overrides: Option<ScenarioOverridesDto>,
}

/// Scenario config overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScenarioOverridesDto {
    /// Latency range in milliseconds [min, max].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<[u64; 2]>,
    /// Token count range [min, max].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<[u32; 2]>,
    /// Error rate (0.0 - 1.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_rate: Option<f64>,
    /// Error type to simulate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
}

/// Request to start synthetic traffic.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StartSyntheticRequest {
    /// Requests per minute (1-1000).
    pub requests_per_minute: u32,
    /// Scenarios with weights.
    pub scenarios: Vec<ScenarioConfigDto>,
    /// Route ID to use for requests (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    /// API Key ID to use for requests (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_id: Option<String>,
}

/// Request to update synthetic traffic config.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateSyntheticRequest {
    /// Requests per minute (1-1000).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requests_per_minute: Option<u32>,
    /// Scenarios with weights.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenarios: Option<Vec<ScenarioConfigDto>>,
    /// Route ID to use for requests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    /// API Key ID to use for requests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_id: Option<String>,
}

/// Request to send a single test request.
#[derive(Debug, Clone, Deserialize)]
pub struct TestSyntheticRequest {
    /// Scenario ID to test (e.g., "scn_success_fast").
    pub scenario_id: String,
    /// Optional config overrides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overrides: Option<ScenarioOverridesDto>,
}

/// Response from a test request.
#[derive(Debug, Clone, Serialize)]
pub struct TestSyntheticResponse {
    /// Whether the test succeeded.
    pub success: bool,
    /// Latency in milliseconds.
    pub latency_ms: u64,
    /// Token counts (if applicable).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<TestTokensDto>,
    /// Error message (if failed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// List of metrics that were recorded.
    pub metrics_recorded: Vec<String>,
}

/// Token counts from test request.
#[derive(Debug, Clone, Serialize)]
pub struct TestTokensDto {
    /// Input tokens.
    pub input: u32,
    /// Output tokens.
    pub output: u32,
}

/// Synthetic traffic configuration response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SyntheticConfigResponse {
    /// Configuration ID.
    pub id: String,
    /// Workspace ID.
    pub workspace_id: String,
    /// Whether synthetic traffic is enabled.
    pub enabled: bool,
    /// Requests per minute.
    pub requests_per_minute: u32,
    /// Scenarios with weights.
    pub scenarios: Vec<ScenarioConfigDto>,
    /// Route ID being used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    /// API Key ID being used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_id: Option<String>,
    /// Whether currently running.
    pub is_running: bool,
    /// When traffic was started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    /// When traffic was stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_at: Option<String>,
    /// Total requests sent.
    pub requests_sent: i64,
    /// Statistics.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<SyntheticStatsDto>,
}

/// Synthetic traffic statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SyntheticStatsDto {
    /// Total successful requests.
    pub success_count: i64,
    /// Total error requests.
    pub error_count: i64,
    /// Total tokens generated.
    pub total_tokens: i64,
    /// Average latency in milliseconds.
    pub avg_latency_ms: f64,
}

/// Scenario template response.
#[derive(Debug, Clone, Serialize)]
pub struct ScenarioTemplateResponse {
    /// Scenario ID.
    pub id: String,
    /// Scenario name.
    pub name: String,
    /// Description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Scenario type (success, error, slow, quota).
    pub scenario_type: String,
    /// Default configuration.
    pub config: ScenarioOverridesDto,
    /// Whether this is a system-defined scenario.
    pub is_system: bool,
}

/// List scenarios response.
#[derive(Debug, Clone, Serialize)]
pub struct ListScenariosResponse {
    /// Available scenarios.
    pub scenarios: Vec<ScenarioTemplateResponse>,
}

/// Synthetic traffic status response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SyntheticStatusResponse {
    /// Whether synthetic traffic is enabled.
    pub enabled: bool,
    /// Whether currently running.
    pub is_running: bool,
    /// Current configuration (if enabled).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<SyntheticConfigResponse>,
}

/// Simple success response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SyntheticActionResponse {
    /// Success status.
    pub success: bool,
    /// Action message.
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== ScenarioConfigDto Tests ====================

    #[test]
    fn test_scenario_config_dto_deserialize() {
        let json = r#"{
            "scenario_id": "scn_success_fast",
            "weight": 0.5
        }"#;

        let config: ScenarioConfigDto = serde_json::from_str(json).unwrap();
        assert_eq!(config.scenario_id, "scn_success_fast");
        assert_eq!(config.weight, 0.5);
        assert!(config.overrides.is_none());
    }

    #[test]
    fn test_scenario_config_dto_with_overrides() {
        let json = r#"{
            "scenario_id": "scn_success_fast",
            "weight": 0.5,
            "overrides": {
                "latency_ms": [100, 200],
                "tokens": [50, 100],
                "error_rate": 0.1,
                "error_type": "rate_limit"
            }
        }"#;

        let config: ScenarioConfigDto = serde_json::from_str(json).unwrap();
        assert!(config.overrides.is_some());
        let overrides = config.overrides.unwrap();
        assert_eq!(overrides.latency_ms, Some([100, 200]));
        assert_eq!(overrides.tokens, Some([50, 100]));
        assert_eq!(overrides.error_rate, Some(0.1));
        assert_eq!(overrides.error_type, Some("rate_limit".to_string()));
    }

    #[test]
    fn test_scenario_config_dto_serialize_skip_none() {
        let config = ScenarioConfigDto {
            scenario_id: "scn_test".to_string(),
            weight: 0.5,
            overrides: None,
        };

        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.contains("overrides"));
    }

    // ==================== ScenarioOverridesDto Tests ====================

    #[test]
    fn test_scenario_overrides_dto_partial() {
        let json = r#"{
            "latency_ms": [100, 200]
        }"#;

        let overrides: ScenarioOverridesDto = serde_json::from_str(json).unwrap();
        assert_eq!(overrides.latency_ms, Some([100, 200]));
        assert!(overrides.tokens.is_none());
        assert!(overrides.error_rate.is_none());
        assert!(overrides.error_type.is_none());
    }

    #[test]
    fn test_scenario_overrides_dto_all_fields() {
        let json = r#"{
            "latency_ms": [50, 150],
            "tokens": [100, 500],
            "error_rate": 0.25,
            "error_type": "timeout"
        }"#;

        let overrides: ScenarioOverridesDto = serde_json::from_str(json).unwrap();
        assert_eq!(overrides.latency_ms, Some([50, 150]));
        assert_eq!(overrides.tokens, Some([100, 500]));
        assert_eq!(overrides.error_rate, Some(0.25));
        assert_eq!(overrides.error_type, Some("timeout".to_string()));
    }

    // ==================== StartSyntheticRequest Tests ====================

    #[test]
    fn test_start_synthetic_request_basic() {
        let json = r#"{
            "requests_per_minute": 60,
            "scenarios": [
                {"scenario_id": "scn_success_fast", "weight": 0.7},
                {"scenario_id": "scn_error_ratelimit", "weight": 0.3}
            ]
        }"#;

        let req: StartSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.requests_per_minute, 60);
        assert_eq!(req.scenarios.len(), 2);
        assert!(req.route_id.is_none());
        assert!(req.api_key_id.is_none());
    }

    #[test]
    fn test_start_synthetic_request_with_optional_fields() {
        let json = r#"{
            "requests_per_minute": 120,
            "scenarios": [
                {"scenario_id": "scn_success_fast", "weight": 1.0}
            ],
            "route_id": "rt_abc123",
            "api_key_id": "key_xyz789"
        }"#;

        let req: StartSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.requests_per_minute, 120);
        assert_eq!(req.route_id, Some("rt_abc123".to_string()));
        assert_eq!(req.api_key_id, Some("key_xyz789".to_string()));
    }

    #[test]
    fn test_start_synthetic_request_weight_sum() {
        let json = r#"{
            "requests_per_minute": 60,
            "scenarios": [
                {"scenario_id": "scn_success_fast", "weight": 0.5},
                {"scenario_id": "scn_success_normal", "weight": 0.3},
                {"scenario_id": "scn_error_ratelimit", "weight": 0.2}
            ]
        }"#;

        let req: StartSyntheticRequest = serde_json::from_str(json).unwrap();
        let total_weight: f64 = req.scenarios.iter().map(|s| s.weight).sum();
        assert!(
            (total_weight - 1.0).abs() < 0.01,
            "Weights should sum to 1.0"
        );
    }

    #[test]
    fn test_start_synthetic_request_rpm_bounds() {
        // Test minimum RPM
        let json = r#"{
            "requests_per_minute": 1,
            "scenarios": [{"scenario_id": "scn_test", "weight": 1.0}]
        }"#;
        let req: StartSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.requests_per_minute, 1);

        // Test maximum RPM
        let json = r#"{
            "requests_per_minute": 1000,
            "scenarios": [{"scenario_id": "scn_test", "weight": 1.0}]
        }"#;
        let req: StartSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.requests_per_minute, 1000);
    }

    // ==================== UpdateSyntheticRequest Tests ====================

    #[test]
    fn test_update_synthetic_request_all_none() {
        let json = r#"{}"#;

        let req: UpdateSyntheticRequest = serde_json::from_str(json).unwrap();
        assert!(req.requests_per_minute.is_none());
        assert!(req.scenarios.is_none());
        assert!(req.route_id.is_none());
        assert!(req.api_key_id.is_none());
    }

    #[test]
    fn test_update_synthetic_request_partial() {
        let json = r#"{
            "requests_per_minute": 100
        }"#;

        let req: UpdateSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.requests_per_minute, Some(100));
        assert!(req.scenarios.is_none());
    }

    #[test]
    fn test_update_synthetic_request_scenarios_only() {
        let json = r#"{
            "scenarios": [
                {"scenario_id": "scn_new", "weight": 1.0}
            ]
        }"#;

        let req: UpdateSyntheticRequest = serde_json::from_str(json).unwrap();
        assert!(req.requests_per_minute.is_none());
        assert!(req.scenarios.is_some());
        assert_eq!(req.scenarios.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn test_update_synthetic_request_all_fields() {
        let json = r#"{
            "requests_per_minute": 200,
            "scenarios": [
                {"scenario_id": "scn_test", "weight": 1.0}
            ],
            "route_id": "rt_new",
            "api_key_id": "key_new"
        }"#;

        let req: UpdateSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.requests_per_minute, Some(200));
        assert!(req.scenarios.is_some());
        assert_eq!(req.route_id, Some("rt_new".to_string()));
        assert_eq!(req.api_key_id, Some("key_new".to_string()));
    }

    // ==================== SyntheticConfigResponse Tests ====================

    #[test]
    fn test_synthetic_config_response_serialize() {
        let response = SyntheticConfigResponse {
            id: "stc_123".to_string(),
            workspace_id: "ws_456".to_string(),
            enabled: true,
            requests_per_minute: 60,
            scenarios: vec![ScenarioConfigDto {
                scenario_id: "scn_test".to_string(),
                weight: 1.0,
                overrides: None,
            }],
            route_id: Some("rt_789".to_string()),
            api_key_id: None,
            is_running: true,
            started_at: Some("2024-01-01T00:00:00Z".to_string()),
            stopped_at: None,
            requests_sent: 100,
            stats: None,
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("stc_123"));
        assert!(json.contains("ws_456"));
        assert!(json.contains("\"enabled\":true"));
        assert!(json.contains("\"is_running\":true"));
        assert!(!json.contains("api_key_id")); // None should be skipped
        assert!(!json.contains("stopped_at")); // None should be skipped
    }

    // ==================== SyntheticStatsDto Tests ====================

    #[test]
    fn test_synthetic_stats_dto_roundtrip() {
        let stats = SyntheticStatsDto {
            success_count: 100,
            error_count: 10,
            total_tokens: 50000,
            avg_latency_ms: 250.5,
        };

        let json = serde_json::to_string(&stats).unwrap();
        let parsed: SyntheticStatsDto = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.success_count, 100);
        assert_eq!(parsed.error_count, 10);
        assert_eq!(parsed.total_tokens, 50000);
        assert!((parsed.avg_latency_ms - 250.5).abs() < 0.01);
    }

    // ==================== SyntheticStatusResponse Tests ====================

    #[test]
    fn test_synthetic_status_response_disabled() {
        let response = SyntheticStatusResponse {
            enabled: false,
            is_running: false,
            config: None,
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"enabled\":false"));
        assert!(json.contains("\"is_running\":false"));
        assert!(!json.contains("config")); // None should be skipped
    }

    #[test]
    fn test_synthetic_status_response_enabled() {
        let config = SyntheticConfigResponse {
            id: "stc_123".to_string(),
            workspace_id: "ws_456".to_string(),
            enabled: true,
            requests_per_minute: 60,
            scenarios: vec![],
            route_id: None,
            api_key_id: None,
            is_running: true,
            started_at: None,
            stopped_at: None,
            requests_sent: 0,
            stats: None,
        };

        let response = SyntheticStatusResponse {
            enabled: true,
            is_running: true,
            config: Some(config),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"enabled\":true"));
        assert!(json.contains("stc_123"));
    }

    // ==================== SyntheticActionResponse Tests ====================

    #[test]
    fn test_synthetic_action_response_success() {
        let response = SyntheticActionResponse {
            success: true,
            message: "Synthetic traffic started".to_string(),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"success\":true"));
        assert!(json.contains("Synthetic traffic started"));
    }

    #[test]
    fn test_synthetic_action_response_failure() {
        let response = SyntheticActionResponse {
            success: false,
            message: "Invalid configuration".to_string(),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"success\":false"));
        assert!(json.contains("Invalid configuration"));
    }

    // ==================== ScenarioTemplateResponse Tests ====================

    #[test]
    fn test_scenario_template_response_serialize() {
        let template = ScenarioTemplateResponse {
            id: "scn_success_fast".to_string(),
            name: "Fast Success".to_string(),
            description: Some("Fast successful response".to_string()),
            scenario_type: "success".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([50, 200]),
                tokens: Some([100, 500]),
                error_rate: None,
                error_type: None,
            },
            is_system: true,
        };

        let json = serde_json::to_string(&template).unwrap();
        assert!(json.contains("scn_success_fast"));
        assert!(json.contains("Fast Success"));
        assert!(json.contains("\"is_system\":true"));
    }

    #[test]
    fn test_scenario_template_response_no_description() {
        let template = ScenarioTemplateResponse {
            id: "scn_custom".to_string(),
            name: "Custom Scenario".to_string(),
            description: None,
            scenario_type: "custom".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: None,
                tokens: None,
                error_rate: None,
                error_type: None,
            },
            is_system: false,
        };

        let json = serde_json::to_string(&template).unwrap();
        assert!(!json.contains("description")); // None should be skipped
        assert!(json.contains("\"is_system\":false"));
    }

    // ==================== ListScenariosResponse Tests ====================

    #[test]
    fn test_list_scenarios_response() {
        let response = ListScenariosResponse {
            scenarios: vec![
                ScenarioTemplateResponse {
                    id: "scn_1".to_string(),
                    name: "Scenario 1".to_string(),
                    description: None,
                    scenario_type: "success".to_string(),
                    config: ScenarioOverridesDto {
                        latency_ms: None,
                        tokens: None,
                        error_rate: None,
                        error_type: None,
                    },
                    is_system: true,
                },
                ScenarioTemplateResponse {
                    id: "scn_2".to_string(),
                    name: "Scenario 2".to_string(),
                    description: None,
                    scenario_type: "error".to_string(),
                    config: ScenarioOverridesDto {
                        latency_ms: None,
                        tokens: None,
                        error_rate: Some(1.0),
                        error_type: Some("server_error".to_string()),
                    },
                    is_system: true,
                },
            ],
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("scn_1"));
        assert!(json.contains("scn_2"));
        assert!(json.contains("\"scenarios\":"));
    }

    #[test]
    fn test_list_scenarios_response_empty() {
        let response = ListScenariosResponse { scenarios: vec![] };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"scenarios\":[]"));
    }

    // ==================== TestSyntheticRequest Tests ====================

    #[test]
    fn test_test_synthetic_request_basic() {
        let json = r#"{
            "scenario_id": "scn_success_fast"
        }"#;

        let req: TestSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.scenario_id, "scn_success_fast");
        assert!(req.overrides.is_none());
    }

    #[test]
    fn test_test_synthetic_request_with_overrides() {
        let json = r#"{
            "scenario_id": "scn_success_fast",
            "overrides": {
                "latency_ms": [100, 200],
                "tokens": [500, 500]
            }
        }"#;

        let req: TestSyntheticRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.scenario_id, "scn_success_fast");
        assert!(req.overrides.is_some());
        let overrides = req.overrides.unwrap();
        assert_eq!(overrides.latency_ms, Some([100, 200]));
        assert_eq!(overrides.tokens, Some([500, 500]));
    }

    // ==================== TestSyntheticResponse Tests ====================

    #[test]
    fn test_test_synthetic_response_success() {
        let response = TestSyntheticResponse {
            success: true,
            latency_ms: 150,
            tokens: Some(TestTokensDto {
                input: 50,
                output: 500,
            }),
            error: None,
            metrics_recorded: vec![
                "orthic_gateway_requests_total".to_string(),
                "orthic_gateway_latency_histogram".to_string(),
            ],
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"success\":true"));
        assert!(json.contains("\"latency_ms\":150"));
        assert!(json.contains("\"input\":50"));
        assert!(json.contains("\"output\":500"));
        assert!(!json.contains("error")); // None should be skipped
    }

    #[test]
    fn test_test_synthetic_response_error() {
        let response = TestSyntheticResponse {
            success: false,
            latency_ms: 50,
            tokens: None,
            error: Some("Simulated error: rate_limit".to_string()),
            metrics_recorded: vec!["orthic_gateway_requests_total".to_string()],
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"success\":false"));
        assert!(json.contains("rate_limit"));
        assert!(!json.contains("tokens")); // None should be skipped
    }

    // ==================== TestTokensDto Tests ====================

    #[test]
    fn test_test_tokens_dto() {
        let tokens = TestTokensDto {
            input: 100,
            output: 1000,
        };

        let json = serde_json::to_string(&tokens).unwrap();
        assert!(json.contains("\"input\":100"));
        assert!(json.contains("\"output\":1000"));
    }
}
