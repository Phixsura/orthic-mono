//! Synthetic traffic API handlers.
//!
//! Provides endpoints for managing synthetic traffic generation:
//! - GET /api/synthetic/status - Get current status
//! - GET /api/synthetic/scenarios - List available scenarios
//! - POST /api/synthetic/start - Start synthetic traffic
//! - POST /api/synthetic/stop - Stop synthetic traffic
//! - PUT /api/synthetic/config - Update configuration
//! - POST /api/synthetic/test - Send a single test request

use crate::dto::synthetic::{
    ListScenariosResponse, ScenarioConfigDto, ScenarioOverridesDto, ScenarioTemplateResponse,
    StartSyntheticRequest, SyntheticActionResponse, SyntheticConfigResponse, SyntheticStatsDto,
    SyntheticStatusResponse, TestSyntheticRequest, TestSyntheticResponse, TestTokensDto,
    UpdateSyntheticRequest,
};
use crate::error::ConsoleError;
use crate::middleware::UserContext;
use crate::AppState;
use axum::{
    extract::State,
    routing::{get, post, put},
    Extension, Json, Router,
};
use orthic_storage::SyntheticTrafficConfigChangeset;
use rand::Rng as _;
use std::sync::Arc;
use std::time::Instant;

/// Create synthetic traffic routes.
pub fn synthetic_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/status", get(get_status))
        .route("/scenarios", get(list_scenarios))
        .route("/start", post(start_traffic))
        .route("/stop", post(stop_traffic))
        .route("/config", put(update_config))
        .route("/test", post(test_request))
}

/// GET /api/synthetic/status - Get current synthetic traffic status.
async fn get_status(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
) -> Result<Json<SyntheticStatusResponse>, ConsoleError> {
    let workspace_id = user
        .workspace_id
        .as_deref()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    let config = state.store.get_synthetic_config(workspace_id).await?;

    let response = match config {
        Some(cfg) => {
            let scenarios: Vec<ScenarioConfigDto> =
                serde_json::from_value(cfg.scenarios.clone()).unwrap_or_default();
            let stats: Option<SyntheticStatsDto> = cfg
                .stats
                .clone()
                .and_then(|s| serde_json::from_value(s).ok());

            SyntheticStatusResponse {
                enabled: cfg.enabled,
                is_running: cfg.is_running,
                config: Some(SyntheticConfigResponse {
                    id: cfg.id,
                    workspace_id: cfg.workspace_id,
                    enabled: cfg.enabled,
                    requests_per_minute: cfg.requests_per_minute as u32,
                    scenarios,
                    route_id: cfg.route_id,
                    api_key_id: cfg.api_key_id,
                    is_running: cfg.is_running,
                    started_at: cfg.started_at.map(|t| t.to_rfc3339()),
                    stopped_at: cfg.stopped_at.map(|t| t.to_rfc3339()),
                    requests_sent: cfg.requests_sent,
                    stats,
                }),
            }
        }
        None => SyntheticStatusResponse {
            enabled: false,
            is_running: false,
            config: None,
        },
    };

    orthic_telemetry::debug_!(
        workspace_id = workspace_id,
        "synthetic status queried"
    );

    Ok(Json(response))
}

/// GET /api/synthetic/scenarios - List available scenario templates.
async fn list_scenarios(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
) -> Result<Json<ListScenariosResponse>, ConsoleError> {
    // Fetch scenarios from database
    let db_scenarios = state.store.list_synthetic_scenarios(None).await?;

    // Convert to response format
    let scenarios: Vec<ScenarioTemplateResponse> = db_scenarios
        .into_iter()
        .map(|s| {
            let config: ScenarioOverridesDto =
                serde_json::from_value(s.config).unwrap_or(ScenarioOverridesDto {
                    latency_ms: None,
                    tokens: None,
                    error_rate: None,
                    error_type: None,
                });
            ScenarioTemplateResponse {
                id: s.id,
                name: s.name,
                description: s.description,
                scenario_type: s.scenario_type,
                config,
                is_system: s.is_system,
            }
        })
        .collect();

    // If database is empty, return hardcoded defaults
    if scenarios.is_empty() {
        return Ok(Json(ListScenariosResponse {
            scenarios: get_default_scenarios(),
        }));
    }

    Ok(Json(ListScenariosResponse { scenarios }))
}

/// POST /api/synthetic/start - Start synthetic traffic generation.
async fn start_traffic(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<StartSyntheticRequest>,
) -> Result<Json<SyntheticActionResponse>, ConsoleError> {
    let workspace_id = user
        .workspace_id
        .as_deref()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    // Validate request
    if req.requests_per_minute < 1 || req.requests_per_minute > 1000 {
        return Ok(Json(SyntheticActionResponse {
            success: false,
            message: "requests_per_minute must be between 1 and 1000".to_string(),
        }));
    }

    if req.scenarios.is_empty() {
        return Ok(Json(SyntheticActionResponse {
            success: false,
            message: "At least one scenario is required".to_string(),
        }));
    }

    // Validate weights sum to approximately 1.0
    let total_weight: f64 = req.scenarios.iter().map(|s| s.weight).sum();
    if !(0.99..=1.01).contains(&total_weight) {
        return Ok(Json(SyntheticActionResponse {
            success: false,
            message: format!(
                "Scenario weights must sum to 1.0, got {}",
                total_weight
            ),
        }));
    }

    // Create or update config
    let scenarios_json = serde_json::to_value(&req.scenarios).unwrap_or_default();
    let changeset = SyntheticTrafficConfigChangeset::new()
        .enabled(true)
        .requests_per_minute(req.requests_per_minute as i32)
        .scenarios(scenarios_json)
        .route_id(req.route_id)
        .api_key_id(req.api_key_id)
        .is_running(true)
        .started_at(Some(chrono::Utc::now()))
        .requests_sent(0);

    state
        .store
        .upsert_synthetic_config(workspace_id, changeset)
        .await?;

    orthic_telemetry::info_!(
        workspace_id = workspace_id,
        rpm = req.requests_per_minute,
        scenarios = req.scenarios.len(),
        "synthetic traffic started"
    );

    Ok(Json(SyntheticActionResponse {
        success: true,
        message: format!(
            "Synthetic traffic started: {} RPM with {} scenarios",
            req.requests_per_minute,
            req.scenarios.len()
        ),
    }))
}

/// POST /api/synthetic/stop - Stop synthetic traffic generation.
async fn stop_traffic(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
) -> Result<Json<SyntheticActionResponse>, ConsoleError> {
    let workspace_id = user
        .workspace_id
        .as_deref()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    // Update config to stop running
    match state.store.stop_synthetic_traffic(workspace_id).await {
        Ok(_) => {
            orthic_telemetry::info_!(
                workspace_id = workspace_id,
                "synthetic traffic stopped"
            );

            Ok(Json(SyntheticActionResponse {
                success: true,
                message: "Synthetic traffic stopped".to_string(),
            }))
        }
        Err(orthic_storage::StorageError::NotFound(_)) => {
            Ok(Json(SyntheticActionResponse {
                success: false,
                message: "No synthetic traffic config found for this workspace".to_string(),
            }))
        }
        Err(e) => Err(ConsoleError::internal(e.to_string())),
    }
}

/// PUT /api/synthetic/config - Update synthetic traffic configuration.
async fn update_config(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<UpdateSyntheticRequest>,
) -> Result<Json<SyntheticActionResponse>, ConsoleError> {
    let workspace_id = user
        .workspace_id
        .as_deref()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    // Validate requests_per_minute if provided
    if let Some(rpm) = req.requests_per_minute {
        if !(1..=1000).contains(&rpm) {
            return Ok(Json(SyntheticActionResponse {
                success: false,
                message: "requests_per_minute must be between 1 and 1000".to_string(),
            }));
        }
    }

    // Validate weights if scenarios provided
    if let Some(ref scenarios) = req.scenarios {
        if scenarios.is_empty() {
            return Ok(Json(SyntheticActionResponse {
                success: false,
                message: "At least one scenario is required".to_string(),
            }));
        }

        let total_weight: f64 = scenarios.iter().map(|s| s.weight).sum();
        if !(0.99..=1.01).contains(&total_weight) {
            return Ok(Json(SyntheticActionResponse {
                success: false,
                message: format!(
                    "Scenario weights must sum to 1.0, got {}",
                    total_weight
                ),
            }));
        }
    }

    // Build changeset with only provided fields
    let mut changeset = SyntheticTrafficConfigChangeset::new();

    if let Some(rpm) = req.requests_per_minute {
        changeset = changeset.requests_per_minute(rpm as i32);
    }

    if let Some(ref scenarios) = req.scenarios {
        let scenarios_json = serde_json::to_value(scenarios).unwrap_or_default();
        changeset = changeset.scenarios(scenarios_json);
    }

    if let Some(route_id) = req.route_id {
        changeset = changeset.route_id(Some(route_id));
    }

    if let Some(api_key_id) = req.api_key_id {
        changeset = changeset.api_key_id(Some(api_key_id));
    }

    match state
        .store
        .update_synthetic_config(workspace_id, changeset)
        .await
    {
        Ok(_) => {
            orthic_telemetry::info_!(
                workspace_id = workspace_id,
                "synthetic config updated"
            );

            Ok(Json(SyntheticActionResponse {
                success: true,
                message: "Synthetic traffic configuration updated".to_string(),
            }))
        }
        Err(orthic_storage::StorageError::NotFound(_)) => {
            Ok(Json(SyntheticActionResponse {
                success: false,
                message: "No synthetic traffic config found. Start synthetic traffic first."
                    .to_string(),
            }))
        }
        Err(e) => Err(ConsoleError::internal(e.to_string())),
    }
}

/// Get default hardcoded scenarios (used as fallback if database is empty).
fn get_default_scenarios() -> Vec<ScenarioTemplateResponse> {
    vec![
        ScenarioTemplateResponse {
            id: "scn_success_fast".to_string(),
            name: "Fast Success".to_string(),
            description: Some("Fast successful response (50-200ms, 100-500 tokens)".to_string()),
            scenario_type: "success".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([50, 200]),
                tokens: Some([100, 500]),
                error_rate: None,
                error_type: None,
            },
            is_system: true,
        },
        ScenarioTemplateResponse {
            id: "scn_success_normal".to_string(),
            name: "Normal Success".to_string(),
            description: Some(
                "Normal successful response (200-800ms, 500-2000 tokens)".to_string(),
            ),
            scenario_type: "success".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([200, 800]),
                tokens: Some([500, 2000]),
                error_rate: None,
                error_type: None,
            },
            is_system: true,
        },
        ScenarioTemplateResponse {
            id: "scn_success_slow".to_string(),
            name: "Slow Success".to_string(),
            description: Some("Slow successful response (1-3s, 1000-4000 tokens)".to_string()),
            scenario_type: "success".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([1000, 3000]),
                tokens: Some([1000, 4000]),
                error_rate: None,
                error_type: None,
            },
            is_system: true,
        },
        ScenarioTemplateResponse {
            id: "scn_error_ratelimit".to_string(),
            name: "Rate Limit Error".to_string(),
            description: Some("Provider rate limit error (429)".to_string()),
            scenario_type: "error".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([50, 100]),
                tokens: None,
                error_rate: Some(1.0),
                error_type: Some("rate_limit".to_string()),
            },
            is_system: true,
        },
        ScenarioTemplateResponse {
            id: "scn_error_server".to_string(),
            name: "Server Error".to_string(),
            description: Some("Internal server error (500)".to_string()),
            scenario_type: "error".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([50, 100]),
                tokens: None,
                error_rate: Some(1.0),
                error_type: Some("server_error".to_string()),
            },
            is_system: true,
        },
        ScenarioTemplateResponse {
            id: "scn_quota_rpm".to_string(),
            name: "RPM Quota Exceeded".to_string(),
            description: Some("Requests per minute quota exceeded".to_string()),
            scenario_type: "quota".to_string(),
            config: ScenarioOverridesDto {
                latency_ms: Some([50, 100]),
                tokens: None,
                error_rate: Some(1.0),
                error_type: Some("quota_rpm".to_string()),
            },
            is_system: true,
        },
    ]
}

/// POST /api/synthetic/test - Send a single test request.
///
/// This endpoint sends a single synthetic request using the specified scenario
/// and returns detailed results including latency, tokens, and which metrics were recorded.
async fn test_request(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<TestSyntheticRequest>,
) -> Result<Json<TestSyntheticResponse>, ConsoleError> {
    let workspace_id = user
        .workspace_id
        .as_deref()
        .ok_or_else(ConsoleError::workspace_context_missing)?;

    // Look up scenario template
    let scenario = state.store.get_synthetic_scenario(&req.scenario_id).await?;

    // Fall back to defaults if not found in database
    let (latency_range, tokens_range, error_rate, error_type) = match scenario {
        Some(s) => {
            let config = s.config;
            let latency = config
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

            let error_rate = config.get("error_rate").and_then(|v| v.as_f64()).unwrap_or(0.0);

            let error_type = config
                .get("error_type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            (latency, tokens, error_rate, error_type)
        }
        None => {
            // Check hardcoded defaults
            let default = get_default_scenarios()
                .into_iter()
                .find(|s| s.id == req.scenario_id);

            match default {
                Some(s) => (
                    s.config.latency_ms.unwrap_or([100, 500]),
                    s.config.tokens.map(|t| [t[0], t[1]]).unwrap_or([100, 500]),
                    s.config.error_rate.unwrap_or(0.0),
                    s.config.error_type.unwrap_or_default(),
                ),
                None => {
                    return Ok(Json(TestSyntheticResponse {
                        success: false,
                        latency_ms: 0,
                        tokens: None,
                        error: Some(format!("Scenario not found: {}", req.scenario_id)),
                        metrics_recorded: vec![],
                    }));
                }
            }
        }
    };

    // Apply overrides if provided
    let (latency_range, tokens_range, error_rate, error_type) = if let Some(overrides) = req.overrides
    {
        (
            overrides.latency_ms.unwrap_or(latency_range),
            overrides
                .tokens
                .map(|t| [t[0], t[1]])
                .unwrap_or(tokens_range),
            overrides.error_rate.unwrap_or(error_rate),
            overrides.error_type.unwrap_or(error_type),
        )
    } else {
        (latency_range, tokens_range, error_rate, error_type)
    };

    // Start timing
    let start = Instant::now();

    // Simulate latency
    let latency_ms = rand::thread_rng().gen_range(latency_range[0]..=latency_range[1]);
    tokio::time::sleep(std::time::Duration::from_millis(latency_ms)).await;

    let elapsed_ms = start.elapsed().as_millis() as u64;

    // Check if this should be an error scenario
    let should_error = error_rate > 0.0 && rand::thread_rng().gen::<f64>() < error_rate;

    if should_error {
        // Record error metrics via Prometheus
        let labels = orthic_telemetry::metrics::RequestLabels {
            org_id: "synthetic",
            workspace_id,
            route_id: "synthetic_route",
            provider: "synthetic_provider",
            model: "synthetic-model",
            status: "error",
            error_type: &error_type,
            streaming: false,
        };
        orthic_telemetry::metrics::record_request(&labels);
        orthic_telemetry::metrics::record_request_duration(&labels, elapsed_ms as f64 / 1000.0);

        orthic_telemetry::debug_!(
            workspace_id = workspace_id,
            scenario_id = req.scenario_id,
            error_type = error_type,
            latency_ms = elapsed_ms,
            "synthetic test request (error)"
        );

        return Ok(Json(TestSyntheticResponse {
            success: false,
            latency_ms: elapsed_ms,
            tokens: None,
            error: Some(format!("Simulated error: {}", error_type)),
            metrics_recorded: vec![
                "orthic_gateway_requests_total".to_string(),
                "orthic_gateway_latency_histogram".to_string(),
                "orthic_gateway_provider_errors_total".to_string(),
            ],
        }));
    }

    // Generate token counts
    let input_tokens = rand::thread_rng().gen_range(tokens_range[0] / 10..=tokens_range[0] / 5);
    let output_tokens = rand::thread_rng().gen_range(tokens_range[0]..=tokens_range[1]);

    // Record success metrics via Prometheus
    let labels = orthic_telemetry::metrics::RequestLabels {
        org_id: "synthetic",
        workspace_id,
        route_id: "synthetic_route",
        provider: "synthetic_provider",
        model: "synthetic-model",
        status: "success",
        error_type: "none",
        streaming: false,
    };
    orthic_telemetry::metrics::record_request(&labels);
    orthic_telemetry::metrics::record_request_duration(&labels, elapsed_ms as f64 / 1000.0);
    orthic_telemetry::metrics::record_tokens(&labels, input_tokens as u32, output_tokens as u32);

    orthic_telemetry::debug_!(
        workspace_id = workspace_id,
        scenario_id = req.scenario_id,
        latency_ms = elapsed_ms,
        input_tokens = input_tokens,
        output_tokens = output_tokens,
        "synthetic test request (success)"
    );

    Ok(Json(TestSyntheticResponse {
        success: true,
        latency_ms: elapsed_ms,
        tokens: Some(TestTokensDto {
            input: input_tokens,
            output: output_tokens,
        }),
        error: None,
        metrics_recorded: vec![
            "orthic_gateway_requests_total".to_string(),
            "orthic_gateway_latency_histogram".to_string(),
            "orthic_gateway_tokens_input_total".to_string(),
            "orthic_gateway_tokens_output_total".to_string(),
        ],
    }))
}
