//! Test helpers for handler unit tests.
//!
//! Provides builders for creating minimal valid instances of
//! RouteAuthContext and its dependencies without database access.

use crate::pipeline::handlers::RouteAuthContext;
use crate::routing::{ParsedRouteConfig, ResolvedTarget};
use chrono::Utc;
use orthic_storage::{ApiKey, Provider, Route, RouteConfig};

/// Build a minimal valid `RouteAuthContext` with sensible defaults.
///
/// All IDs use the "test_" prefix and the provider type defaults to "openai".
/// Override individual fields on the returned struct as needed.
pub fn test_auth_context() -> RouteAuthContext {
    let now = Utc::now();

    let api_key = ApiKey {
        id: "ak_test_001".to_string(),
        workspace_id: "ws_test_001".to_string(),
        organization_id: "org_test_001".to_string(),
        key_hash: "hash_test_001".to_string(),
        key_prefix: "sk-air-test".to_string(),
        name: Some("test-key".to_string()),
        allowed_route_ids: None,
        rpm_limit: Some(60),
        tpm_limit: Some(100_000),
        rpd_limit: None,
        tpd_limit: None,
        enabled: true,
        expires_at: None,
        last_used_at: None,
        metadata: None,
        creator_id: "user_test_001".to_string(),
        created_at: now,
        updated_at: now,
    };

    let route = Route {
        id: "rt_test_001".to_string(),
        workspace_id: "ws_test_001".to_string(),
        organization_id: "org_test_001".to_string(),
        name: "test-route".to_string(),
        description: None,
        enabled: true,
        metadata: None,
        creator_id: "user_test_001".to_string(),
        created_at: now,
        updated_at: now,
    };

    let route_config = RouteConfig {
        id: "rc_test_001".to_string(),
        route_id: "rt_test_001".to_string(),
        tag: "latest".to_string(),
        strategy: "single".to_string(),
        config_yaml: "routing:\n  targets:\n    - provider_id: prov_test_001\n      model: gpt-4\n"
            .to_string(),
        primary_provider_id: Some("prov_test_001".to_string()),
        primary_model: Some("gpt-4".to_string()),
        is_active: true,
        metadata: None,
        creator_id: "user_test_001".to_string(),
        created_at: now,
        updated_at: now,
    };

    let parsed_config = ParsedRouteConfig::default();

    let provider = Provider {
        id: "prov_test_001".to_string(),
        workspace_id: Some("ws_test_001".to_string()),
        organization_id: Some("org_test_001".to_string()),
        name: "test-provider".to_string(),
        provider_type: "openai".to_string(),
        mode: "platform".to_string(),
        base_url: "https://api.openai.com/v1".to_string(),
        api_key_encrypted: None,
        api_key_nonce: None,
        custom_headers_encrypted: None,
        custom_headers_nonce: None,
        source: "platform".to_string(),
        enabled: true,
        metadata: None,
        key_selection_mode: None,
        creator_id: Some("user_test_001".to_string()),
        created_at: now,
        updated_at: now,
    };

    let target = ResolvedTarget::new("prov_test_001".to_string(), "gpt-4".to_string());

    RouteAuthContext {
        api_key,
        route,
        route_config,
        parsed_config,
        provider,
        target,
        selected_provider_key: None,
    }
}
