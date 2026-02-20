//! OpenAPI documentation for orthic-console API.
//!
//! Provides:
//! - OpenAPI 3.1 specification at `/api-docs/openapi.json`
//! - Swagger UI at `/swagger-ui/`
//!
//! # Feature Flag
//!
//! This module requires the `openapi` feature:
//!
//! ```toml
//! orthic-console = { version = "0.1", features = ["openapi"] }
//! ```

// All types and functions in this module are used by utoipa macros for OpenAPI schema generation.
#![allow(dead_code)]

use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_swagger_ui::SwaggerUi;

use crate::dto::*;

// ============================================================
// Error Response Schema
// ============================================================

/// Error response.
#[derive(utoipa::ToSchema)]
#[schema(example = json!({
    "error": {
        "code": 4010001,
        "message": "Unauthorized"
    }
}))]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

/// Error detail.
#[derive(utoipa::ToSchema)]
pub struct ErrorDetail {
    /// Error code.
    pub code: i32,
    /// Error message.
    pub message: String,
}

// ============================================================
// Security Scheme
// ============================================================

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .description(Some("JWT Bearer token from orthic-user login"))
                        .build(),
                ),
            );
        }
    }
}

// ============================================================
// OpenAPI Specification
// ============================================================

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Orthic Console API",
        version = "0.1.0",
        description = "Management console API for Orthic platform. Provides routes for managing providers, routes, API keys, usage, billing, webhooks, and settings.",
        contact(
            name = "Orthic Team",
            email = "support@orthic.io"
        ),
        license(
            name = "MIT OR Apache-2.0"
        )
    ),
    servers(
        (url = "http://localhost:4000", description = "Local development"),
        (url = "https://console-api.orthic.io", description = "Production")
    ),
    tags(
        (name = "health", description = "Health check routes"),
        (name = "api-keys", description = "API Key management"),
        (name = "providers", description = "LLM Provider management"),
        (name = "routes", description = "Endpoint management"),

        (name = "billing", description = "Billing and credits"),
        (name = "webhooks", description = "Webhook management"),
        (name = "chat-logs", description = "Chat log queries"),
        (name = "pii-rules", description = "PII detection rules"),
        (name = "alerts", description = "Alert rules and budget management"),
        (name = "users", description = "User management"),
        (name = "provider-keys", description = "Provider key management"),
        (name = "dashboards", description = "Custom dashboard management"),
        (name = "metrics", description = "Metrics query and registry"),
        (name = "feedback", description = "User feedback on LLM responses"),
        (name = "synthetic", description = "Synthetic traffic management")
    ),
    paths(
        // Health routes
        crate::api::health::health_check,
        crate::api::health::ready_check,
        // API Key routes
        create_api_key,
        list_api_keys,
        get_api_key,
        update_api_key,
        delete_api_key,
        rotate_api_key,
        // Provider routes
        create_provider,
        list_providers,
        get_provider,
        update_provider,
        delete_provider,
        // Endpoint routes
        create_route,
        list_routes,
        get_route,
        update_route,
        delete_route,

        // Billing routes
        get_credit_account,
        topup_credits,
        list_transactions,
        list_invoices,
        // Webhook routes
        create_webhook,
        list_webhooks,
        get_webhook,
        update_webhook,
        delete_webhook,
        test_webhook,
        list_webhook_deliveries,
        // Chat log routes
        list_chat_logs,
        get_chat_log,
        // PII rule routes
        list_pii_rules,
        create_pii_rule,
        get_pii_rule,
        update_pii_rule,
        delete_pii_rule,
        // Alert routes
        get_budget_status,
        list_alert_rules,
        create_alert_rule,
        update_alert_rule,
        delete_alert_rule,
        list_alert_history,
        // User management routes
        list_users,
        invite_user,
        update_user_role,
        update_user_status,
        // Provider key routes
        list_provider_keys,
        create_provider_key,
        get_provider_key,
        update_provider_key,
        delete_provider_key,
        rotate_provider_key,
        update_key_selection,
        // Dashboard routes
        list_dashboard_projects,
        create_dashboard_project,
        get_dashboard_project,
        update_dashboard_project,
        delete_dashboard_project,
        list_dashboards,
        create_dashboard,
        get_dashboard,
        update_dashboard,
        delete_dashboard,
        duplicate_dashboard,
        export_dashboard,
        import_dashboard,
        list_dashboard_versions,
        create_dashboard_version,
        get_dashboard_version,
        restore_dashboard_version,
        // Metrics routes
        get_metrics_registry,
        query_metrics,
        batch_query_metrics,
        query_range_metrics,
        list_labels,
        list_label_values,
        // Feedback routes
        submit_feedback,
        list_feedback,
        get_feedback_stats,
        get_feedback,
        delete_feedback,
        // Synthetic routes
        get_synthetic_status,
        list_scenarios,
        start_synthetic,
        stop_synthetic,
        update_synthetic_config,
        test_synthetic,
    ),
    components(
        schemas(
            // Health
            crate::api::HealthResponse,
            crate::api::ReadyResponse,
            crate::api::DependencyStatus,
            // Error
            ErrorResponse,
            ErrorDetail,
            // API Keys
            ApiKeyResponse,
            ApiKeyWithSecretResponse,
            ApiKeyListResponse,
            CreateApiKeyRequest,
            UpdateApiKeyRequest,
            // Providers
            ProviderResponse,
            ProviderListResponse,
            CreateProviderRequest,
            UpdateProviderRequest,
            CustomHeader,
            // Routes
            RouteResponse,
            RouteSummaryResponse,
            RouteConfigResponse,
            RouteWithConfigsResponse,
            RouteFeatures,
            RouteListResponse,
            CreateRouteRequest,
            UpdateRouteRequest,
            CreateRouteConfigRequest,
            UpdateRouteConfigRequest,
            CopyRouteConfigRequest,

            // Billing
            CreditAccountResponse,
            TopupRequest,
            TopupResponse,
            TransactionResponse,
            TransactionListResponse,
            InvoiceResponse,
            InvoiceListResponse,
            // Webhooks
            WebhookResponse,
            WebhookWithSecretResponse,
            WebhookListResponse,
            CreateWebhookRequest,
            UpdateWebhookRequest,
            DeliveryResponse,
            DeliveryListResponse,
            TestWebhookResponse,
            // Chat Logs
            crate::dto::chat_log::ChatLogResponse,
            crate::dto::chat_log::ToolUsageResponse,
            crate::dto::chat_log::ListChatLogsResponse,
            crate::dto::chat_log::PaginationResponse,
            // Alerts
            crate::dto::alerts::BudgetStatusResponse,
            crate::dto::alerts::AlertRuleResponse,
            crate::dto::alerts::AlertRuleListResponse,
            crate::dto::alerts::CreateAlertRuleRequest,
            crate::dto::alerts::UpdateAlertRuleRequest,
            crate::dto::alerts::AlertHistoryResponse,
            crate::dto::alerts::AlertHistoryListResponse,
            // Users
            crate::dto::user_mgmt::UserResponse,
            crate::dto::user_mgmt::UserListResponse,
            crate::dto::user_mgmt::InviteUserRequest,
            crate::dto::user_mgmt::InviteUserResponse,
            crate::dto::user_mgmt::UpdateUserRoleRequest,
            crate::dto::user_mgmt::UpdateUserStatusRequest,
            crate::dto::user_mgmt::UserActionResponse,
            // Provider Keys
            ProviderKeyResponse,
            ProviderKeyListResponse,
            ProviderKeyWithSecretResponse,
            CreateProviderKeyRequest,
            UpdateProviderKeyRequest,
            RotateProviderKeyRequest,
            UpdateKeySelectionRequest,
            KeySelectionModeDto,
            HealthStatusDto,
            // Dashboards
            DashboardProjectResponse,
            DashboardProjectListResponse,
            CreateDashboardProjectRequest,
            UpdateDashboardProjectRequest,
            DashboardResponse,
            DashboardSummaryResponse,
            DashboardListResponse,
            CreateDashboardRequest,
            UpdateDashboardRequest,
            DuplicateDashboardRequest,
            ImportGrafanaDashboardRequest,
            ExportDashboardResponse,
            DashboardVersionResponse,
            DashboardVersionListItem,
            DashboardVersionListResponse,
            CreateVersionRequest,
            RestoreVersionRequest,
            // Metrics
            crate::api::metrics::MetricsRegistryResponse,
            crate::api::metrics::MetricsQueryRequest,
            crate::api::metrics::MetricsQueryResponse,
            crate::api::metrics::BatchMetricsQueryRequest,
            crate::api::metrics::BatchMetricsQueryResponse,
            crate::api::metrics::BatchQueryItem,
            crate::api::metrics::BatchQueryResult,
            crate::api::metrics::BatchMetricsMeta,
            crate::api::metrics::QueryMeta,
            crate::api::metrics::MetricResult,
            crate::api::metrics::MetricSeries,
            crate::api::metrics::TimeRange,
            crate::api::metrics::FilterValue,
            crate::service::MetricInfo,
            crate::service::MetricCategory,
            crate::service::MetricType,
            crate::api::metrics::CategoryInfo,
            crate::api::metrics::AggregationsInfo,
            crate::api::metrics::AggregationOption,
            // Feedback
            crate::dto::feedback::SubmitFeedbackRequest,
            crate::dto::feedback::FeedbackResponse,
            crate::dto::feedback::FeedbackListResponse,
            crate::dto::feedback::FeedbackStatsItemResponse,
            crate::dto::feedback::FeedbackSummaryResponse,
            // Synthetic
            crate::dto::synthetic::ScenarioConfigDto,
            crate::dto::synthetic::ScenarioOverridesDto,
            crate::dto::synthetic::StartSyntheticRequest,
            crate::dto::synthetic::SyntheticConfigResponse,
            crate::dto::synthetic::SyntheticStatsDto,
            crate::dto::synthetic::SyntheticStatusResponse,
            crate::dto::synthetic::SyntheticActionResponse,
        )
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

// ============================================================
// API Key Path Operations
// ============================================================

/// Create a new API key
#[utoipa::path(
    post,
    path = "/keys",
    tag = "api-keys",
    request_body = CreateApiKeyRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "API key created", body = ApiKeyWithSecretResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_api_key() {}

/// List API keys
#[utoipa::path(
    get,
    path = "/keys",
    tag = "api-keys",
    params(
        ("enabled" = Option<bool>, Query, description = "Filter by enabled status"),
        ("name" = Option<String>, Query, description = "Filter by name"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of API keys", body = ApiKeyListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_api_keys() {}

/// Get API key by ID
#[utoipa::path(
    get,
    path = "/keys/{id}",
    tag = "api-keys",
    params(("id" = String, Path, description = "API key ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "API key details", body = ApiKeyResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_api_key() {}

/// Update API key
#[utoipa::path(
    patch,
    path = "/keys/{id}",
    tag = "api-keys",
    params(("id" = String, Path, description = "API key ID")),
    request_body = UpdateApiKeyRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "API key updated", body = ApiKeyResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_api_key() {}

/// Delete API key
#[utoipa::path(
    delete,
    path = "/keys/{id}",
    tag = "api-keys",
    params(("id" = String, Path, description = "API key ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "API key deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_api_key() {}

/// Rotate API key secret
#[utoipa::path(
    post,
    path = "/keys/{id}/rotate",
    tag = "api-keys",
    params(("id" = String, Path, description = "API key ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "API key rotated", body = ApiKeyWithSecretResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn rotate_api_key() {}

// ============================================================
// Provider Path Operations
// ============================================================

/// Create a new BYOK provider
#[utoipa::path(
    post,
    path = "/providers",
    tag = "providers",
    request_body = CreateProviderRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Provider created", body = ProviderResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_provider() {}

/// List providers
#[utoipa::path(
    get,
    path = "/providers",
    tag = "providers",
    params(
        ("source" = Option<String>, Query, description = "Filter by source (platform/byok)"),
        ("provider_type" = Option<String>, Query, description = "Filter by provider type"),
        ("enabled" = Option<bool>, Query, description = "Filter by enabled status"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of providers", body = ProviderListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_providers() {}

/// Get provider by ID
#[utoipa::path(
    get,
    path = "/providers/{id}",
    tag = "providers",
    params(("id" = String, Path, description = "Provider ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Provider details", body = ProviderResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_provider() {}

/// Update provider
#[utoipa::path(
    patch,
    path = "/providers/{id}",
    tag = "providers",
    params(("id" = String, Path, description = "Provider ID")),
    request_body = UpdateProviderRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Provider updated", body = ProviderResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Cannot modify platform provider", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_provider() {}

/// Delete provider
#[utoipa::path(
    delete,
    path = "/providers/{id}",
    tag = "providers",
    params(("id" = String, Path, description = "Provider ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Provider deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Cannot delete platform provider", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_provider() {}

// ============================================================
// Endpoint Path Operations
// ============================================================

/// Create a new route
#[utoipa::path(
    post,
    path = "/routes",
    tag = "routes",
    request_body = CreateRouteRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Route created", body = RouteWithConfigsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_route() {}

/// List routes
#[utoipa::path(
    get,
    path = "/routes",
    tag = "routes",
    params(
        ("provider_id" = Option<String>, Query, description = "Filter by provider ID"),
        ("enabled" = Option<bool>, Query, description = "Filter by enabled status"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of routes", body = RouteListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_routes() {}

/// Get route by ID
#[utoipa::path(
    get,
    path = "/routes/{id}",
    tag = "routes",
    params(("id" = String, Path, description = "Route ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Route details", body = RouteWithConfigsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_route() {}

/// Update route
#[utoipa::path(
    patch,
    path = "/routes/{id}",
    tag = "routes",
    params(("id" = String, Path, description = "Route ID")),
    request_body = UpdateRouteRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Route updated", body = RouteWithConfigsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_route() {}

/// Delete route
#[utoipa::path(
    delete,
    path = "/routes/{id}",
    tag = "routes",
    params(("id" = String, Path, description = "Route ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Route deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_route() {}

// ============================================================
// Billing Path Operations
// ============================================================

/// Get credit account
#[utoipa::path(
    get,
    path = "/billing/credits",
    tag = "billing",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Credit account details", body = CreditAccountResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_credit_account() {}

/// Top up credits
#[utoipa::path(
    post,
    path = "/billing/credits/topup",
    tag = "billing",
    request_body = TopupRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Credits topped up", body = TopupResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn topup_credits() {}

/// List transactions
#[utoipa::path(
    get,
    path = "/billing/transactions",
    tag = "billing",
    params(
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of transactions", body = TransactionListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_transactions() {}

/// List invoices
#[utoipa::path(
    get,
    path = "/billing/invoices",
    tag = "billing",
    params(
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of invoices", body = InvoiceListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_invoices() {}

// ============================================================
// Webhook Path Operations
// ============================================================

/// Create a new webhook
#[utoipa::path(
    post,
    path = "/webhooks",
    tag = "webhooks",
    request_body = CreateWebhookRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Webhook created", body = WebhookWithSecretResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_webhook() {}

/// List webhooks
#[utoipa::path(
    get,
    path = "/webhooks",
    tag = "webhooks",
    params(
        ("enabled" = Option<bool>, Query, description = "Filter by enabled status"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of webhooks", body = WebhookListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_webhooks() {}

/// Get webhook by ID
#[utoipa::path(
    get,
    path = "/webhooks/{id}",
    tag = "webhooks",
    params(("id" = String, Path, description = "Webhook ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Webhook details", body = WebhookResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_webhook() {}

/// Update webhook
#[utoipa::path(
    patch,
    path = "/webhooks/{id}",
    tag = "webhooks",
    params(("id" = String, Path, description = "Webhook ID")),
    request_body = UpdateWebhookRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Webhook updated", body = WebhookResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_webhook() {}

/// Delete webhook
#[utoipa::path(
    delete,
    path = "/webhooks/{id}",
    tag = "webhooks",
    params(("id" = String, Path, description = "Webhook ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Webhook deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_webhook() {}

/// Test webhook
#[utoipa::path(
    post,
    path = "/webhooks/{id}/test",
    tag = "webhooks",
    params(("id" = String, Path, description = "Webhook ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Test result", body = TestWebhookResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn test_webhook() {}

/// List webhook deliveries
#[utoipa::path(
    get,
    path = "/webhooks/{id}/deliveries",
    tag = "webhooks",
    params(
        ("id" = String, Path, description = "Webhook ID"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of deliveries", body = DeliveryListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Webhook not found", body = ErrorResponse)
    )
)]
async fn list_webhook_deliveries() {}

// ============================================================
// Chat Log Path Operations
// ============================================================

/// List chat logs
#[utoipa::path(
    get,
    path = "/chat-logs",
    tag = "chat-logs",
    params(
        ("api_key_id" = Option<String>, Query, description = "Filter by API key ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601)"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of chat logs", body = crate::dto::chat_log::ListChatLogsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_chat_logs() {}

/// Get chat log by ID
#[utoipa::path(
    get,
    path = "/chat-logs/{id}",
    tag = "chat-logs",
    params(("id" = String, Path, description = "Chat log ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Chat log details", body = crate::dto::chat_log::ChatLogResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_chat_log() {}

// ============================================================
// PII Rule Path Operations
// ============================================================

/// List PII rules
#[utoipa::path(
    get,
    path = "/pii-rules",
    tag = "pii-rules",
    params(
        ("enabled" = Option<bool>, Query, description = "Filter by enabled status"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of PII rules"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_pii_rules() {}

/// Create PII rule
#[utoipa::path(
    post,
    path = "/pii-rules",
    tag = "pii-rules",
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "PII rule created"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_pii_rule() {}

/// Get PII rule by ID
#[utoipa::path(
    get,
    path = "/pii-rules/{id}",
    tag = "pii-rules",
    params(("id" = String, Path, description = "PII rule ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "PII rule details"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_pii_rule() {}

/// Update PII rule
#[utoipa::path(
    patch,
    path = "/pii-rules/{id}",
    tag = "pii-rules",
    params(("id" = String, Path, description = "PII rule ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "PII rule updated"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_pii_rule() {}

/// Delete PII rule
#[utoipa::path(
    delete,
    path = "/pii-rules/{id}",
    tag = "pii-rules",
    params(("id" = String, Path, description = "PII rule ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "PII rule deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_pii_rule() {}

// ============================================================
// Alert Path Operations
// ============================================================

/// Get budget status
#[utoipa::path(
    get,
    path = "/billing/budget",
    tag = "alerts",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Budget status", body = crate::dto::alerts::BudgetStatusResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_budget_status() {}

/// List alert rules
#[utoipa::path(
    get,
    path = "/alerts/rules",
    tag = "alerts",
    params(
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of alert rules", body = crate::dto::alerts::AlertRuleListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_alert_rules() {}

/// Create alert rule
#[utoipa::path(
    post,
    path = "/alerts/rules",
    tag = "alerts",
    request_body = crate::dto::alerts::CreateAlertRuleRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Alert rule created", body = crate::dto::alerts::AlertRuleResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_alert_rule() {}

/// Update alert rule
#[utoipa::path(
    patch,
    path = "/alerts/rules/{id}",
    tag = "alerts",
    params(("id" = String, Path, description = "Alert rule ID")),
    request_body = crate::dto::alerts::UpdateAlertRuleRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Alert rule updated", body = crate::dto::alerts::AlertRuleResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_alert_rule() {}

/// Delete alert rule
#[utoipa::path(
    delete,
    path = "/alerts/rules/{id}",
    tag = "alerts",
    params(("id" = String, Path, description = "Alert rule ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Alert rule deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_alert_rule() {}

/// List alert history
#[utoipa::path(
    get,
    path = "/alerts/history",
    tag = "alerts",
    params(
        ("rule_id" = Option<String>, Query, description = "Filter by rule ID"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Alert history", body = crate::dto::alerts::AlertHistoryListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_alert_history() {}

// ============================================================
// User Management Path Operations
// ============================================================

/// List users
#[utoipa::path(
    get,
    path = "/users",
    tag = "users",
    params(
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of users", body = crate::dto::user_mgmt::UserListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_users() {}

/// Invite user
#[utoipa::path(
    post,
    path = "/users/invite",
    tag = "users",
    request_body = crate::dto::user_mgmt::InviteUserRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "User invited", body = crate::dto::user_mgmt::InviteUserResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn invite_user() {}

/// Update user role
#[utoipa::path(
    patch,
    path = "/users/{id}/role",
    tag = "users",
    params(("id" = String, Path, description = "User ID")),
    request_body = crate::dto::user_mgmt::UpdateUserRoleRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Role updated", body = crate::dto::user_mgmt::UserActionResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_user_role() {}

/// Update user status
#[utoipa::path(
    patch,
    path = "/users/{id}/status",
    tag = "users",
    params(("id" = String, Path, description = "User ID")),
    request_body = crate::dto::user_mgmt::UpdateUserStatusRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Status updated", body = crate::dto::user_mgmt::UserActionResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_user_status() {}

// ============================================================
// Provider Key Path Operations
// ============================================================

/// List provider keys
#[utoipa::path(
    get,
    path = "/providers/{id}/keys",
    tag = "provider-keys",
    params(("id" = String, Path, description = "Provider ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of provider keys", body = ProviderKeyListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Provider not found", body = ErrorResponse)
    )
)]
async fn list_provider_keys() {}

/// Create provider key
#[utoipa::path(
    post,
    path = "/providers/{id}/keys",
    tag = "provider-keys",
    params(("id" = String, Path, description = "Provider ID")),
    request_body = CreateProviderKeyRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Provider key created", body = ProviderKeyWithSecretResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Provider not found", body = ErrorResponse)
    )
)]
async fn create_provider_key() {}

/// Get provider key
#[utoipa::path(
    get,
    path = "/providers/{id}/keys/{key_id}",
    tag = "provider-keys",
    params(
        ("id" = String, Path, description = "Provider ID"),
        ("key_id" = String, Path, description = "Provider key ID")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Provider key details", body = ProviderKeyResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_provider_key() {}

/// Update provider key
#[utoipa::path(
    patch,
    path = "/providers/{id}/keys/{key_id}",
    tag = "provider-keys",
    params(
        ("id" = String, Path, description = "Provider ID"),
        ("key_id" = String, Path, description = "Provider key ID")
    ),
    request_body = UpdateProviderKeyRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Provider key updated", body = ProviderKeyResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_provider_key() {}

/// Delete provider key
#[utoipa::path(
    delete,
    path = "/providers/{id}/keys/{key_id}",
    tag = "provider-keys",
    params(
        ("id" = String, Path, description = "Provider ID"),
        ("key_id" = String, Path, description = "Provider key ID")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Provider key deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_provider_key() {}

/// Rotate provider key
#[utoipa::path(
    post,
    path = "/providers/{id}/keys/{key_id}/rotate",
    tag = "provider-keys",
    params(
        ("id" = String, Path, description = "Provider ID"),
        ("key_id" = String, Path, description = "Provider key ID")
    ),
    request_body = RotateProviderKeyRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Provider key rotated", body = ProviderKeyWithSecretResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn rotate_provider_key() {}

/// Update key selection mode
#[utoipa::path(
    patch,
    path = "/providers/{id}/key-selection",
    tag = "provider-keys",
    params(("id" = String, Path, description = "Provider ID")),
    request_body = UpdateKeySelectionRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Key selection mode updated"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Provider not found", body = ErrorResponse)
    )
)]
async fn update_key_selection() {}

// ============================================================
// Dashboard Path Operations
// ============================================================

/// List dashboard projects
#[utoipa::path(
    get,
    path = "/dashboard-projects",
    tag = "dashboards",
    params(
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of dashboard projects", body = DashboardProjectListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_dashboard_projects() {}

/// Create dashboard project
#[utoipa::path(
    post,
    path = "/dashboard-projects",
    tag = "dashboards",
    request_body = CreateDashboardProjectRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Project created", body = DashboardProjectResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_dashboard_project() {}

/// Get dashboard project
#[utoipa::path(
    get,
    path = "/dashboard-projects/{id}",
    tag = "dashboards",
    params(("id" = String, Path, description = "Project ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Project details", body = DashboardProjectResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_dashboard_project() {}

/// Update dashboard project
#[utoipa::path(
    patch,
    path = "/dashboard-projects/{id}",
    tag = "dashboards",
    params(("id" = String, Path, description = "Project ID")),
    request_body = UpdateDashboardProjectRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Project updated", body = DashboardProjectResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_dashboard_project() {}

/// Delete dashboard project
#[utoipa::path(
    delete,
    path = "/dashboard-projects/{id}",
    tag = "dashboards",
    params(("id" = String, Path, description = "Project ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Project deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_dashboard_project() {}

/// List dashboards
#[utoipa::path(
    get,
    path = "/dashboards",
    tag = "dashboards",
    params(
        ("project_id" = Option<String>, Query, description = "Filter by project ID"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of dashboards", body = DashboardListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_dashboards() {}

/// Create dashboard
#[utoipa::path(
    post,
    path = "/dashboards",
    tag = "dashboards",
    request_body = CreateDashboardRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Dashboard created", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn create_dashboard() {}

/// Get dashboard
#[utoipa::path(
    get,
    path = "/dashboards/{id}",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Dashboard details", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_dashboard() {}

/// Update dashboard
#[utoipa::path(
    patch,
    path = "/dashboards/{id}",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    request_body = UpdateDashboardRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Dashboard updated", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_dashboard() {}

/// Delete dashboard
#[utoipa::path(
    delete,
    path = "/dashboards/{id}",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Dashboard deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_dashboard() {}

/// Duplicate dashboard
#[utoipa::path(
    post,
    path = "/dashboards/{id}/duplicate",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    request_body = DuplicateDashboardRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Dashboard duplicated", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn duplicate_dashboard() {}

/// Export dashboard
#[utoipa::path(
    get,
    path = "/dashboards/{id}/export",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Dashboard exported", body = ExportDashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn export_dashboard() {}

/// Import dashboard
#[utoipa::path(
    post,
    path = "/dashboards/import",
    tag = "dashboards",
    request_body = ImportGrafanaDashboardRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Dashboard imported", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn import_dashboard() {}

/// List dashboard versions
#[utoipa::path(
    get,
    path = "/dashboards/{id}/versions",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of versions", body = DashboardVersionListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Dashboard not found", body = ErrorResponse)
    )
)]
async fn list_dashboard_versions() {}

/// Create dashboard version
#[utoipa::path(
    post,
    path = "/dashboards/{id}/versions",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    request_body = CreateVersionRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Version created", body = DashboardVersionResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Dashboard not found", body = ErrorResponse)
    )
)]
async fn create_dashboard_version() {}

/// Get dashboard version
#[utoipa::path(
    get,
    path = "/dashboards/{id}/versions/{version}",
    tag = "dashboards",
    params(
        ("id" = String, Path, description = "Dashboard ID"),
        ("version" = i32, Path, description = "Version number")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Version details", body = DashboardVersionResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_dashboard_version() {}

/// Restore dashboard version
#[utoipa::path(
    post,
    path = "/dashboards/{id}/restore",
    tag = "dashboards",
    params(("id" = String, Path, description = "Dashboard ID")),
    request_body = RestoreVersionRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Version restored", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn restore_dashboard_version() {}

// ============================================================
// Metrics Path Operations
// ============================================================

/// Get metrics registry
#[utoipa::path(
    get,
    path = "/metrics/registry",
    tag = "metrics",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Metrics registry", body = crate::api::metrics::MetricsRegistryResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_metrics_registry() {}

/// Query metrics
#[utoipa::path(
    post,
    path = "/metrics/query",
    tag = "metrics",
    request_body = crate::api::metrics::MetricsQueryRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Metrics query result", body = crate::api::metrics::MetricsQueryResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn query_metrics() {}

/// Batch query metrics
#[utoipa::path(
    post,
    path = "/metrics/batch",
    tag = "metrics",
    request_body = crate::api::metrics::BatchMetricsQueryRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Batch metrics result", body = crate::api::metrics::BatchMetricsQueryResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn batch_query_metrics() {}

/// Query range metrics
#[utoipa::path(
    post,
    path = "/metrics/query_range",
    tag = "metrics",
    request_body = crate::api::metrics::MetricsQueryRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Range query result", body = crate::api::metrics::MetricsQueryResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn query_range_metrics() {}

/// List metric labels
#[utoipa::path(
    get,
    path = "/metrics/labels",
    tag = "metrics",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Available labels"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_labels() {}

/// List label values
#[utoipa::path(
    get,
    path = "/metrics/label/{label_name}/values",
    tag = "metrics",
    params(("label_name" = String, Path, description = "Label name")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Label values"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_label_values() {}

// ============================================================
// Feedback Path Operations
// ============================================================

/// Submit feedback
#[utoipa::path(
    post,
    path = "/feedback",
    tag = "feedback",
    request_body = crate::dto::feedback::SubmitFeedbackRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Feedback submitted", body = crate::dto::feedback::FeedbackResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn submit_feedback() {}

/// List feedback
#[utoipa::path(
    get,
    path = "/feedback",
    tag = "feedback",
    params(
        ("rating" = Option<i16>, Query, description = "Filter by rating"),
        ("model" = Option<String>, Query, description = "Filter by model"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("per_page" = Option<i64>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of feedback", body = crate::dto::feedback::FeedbackListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_feedback() {}

/// Get feedback stats
#[utoipa::path(
    get,
    path = "/feedback/stats",
    tag = "feedback",
    params(
        ("start_time" = Option<String>, Query, description = "Start time (ISO 8601)"),
        ("end_time" = Option<String>, Query, description = "End time (ISO 8601)"),
        ("group_by" = Option<String>, Query, description = "Group by: model, route, day, hour")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Feedback statistics", body = crate::dto::feedback::FeedbackSummaryResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_feedback_stats() {}

/// Get feedback by request ID
#[utoipa::path(
    get,
    path = "/feedback/{request_id}",
    tag = "feedback",
    params(("request_id" = String, Path, description = "Request ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Feedback details", body = crate::dto::feedback::FeedbackResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_feedback() {}

/// Delete feedback
#[utoipa::path(
    delete,
    path = "/feedback/{request_id}",
    tag = "feedback",
    params(("request_id" = String, Path, description = "Request ID")),
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Feedback deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn delete_feedback() {}

// ============================================================
// Synthetic Traffic Path Operations
// ============================================================

/// Get synthetic traffic status
#[utoipa::path(
    get,
    path = "/synthetic/status",
    tag = "synthetic",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Synthetic traffic status", body = crate::dto::synthetic::SyntheticStatusResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_synthetic_status() {}

/// List synthetic scenarios
#[utoipa::path(
    get,
    path = "/synthetic/scenarios",
    tag = "synthetic",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of scenarios"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_scenarios() {}

/// Start synthetic traffic
#[utoipa::path(
    post,
    path = "/synthetic/start",
    tag = "synthetic",
    request_body = crate::dto::synthetic::StartSyntheticRequest,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Synthetic traffic started", body = crate::dto::synthetic::SyntheticActionResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn start_synthetic() {}

/// Stop synthetic traffic
#[utoipa::path(
    post,
    path = "/synthetic/stop",
    tag = "synthetic",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Synthetic traffic stopped", body = crate::dto::synthetic::SyntheticActionResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn stop_synthetic() {}

/// Update synthetic config
#[utoipa::path(
    put,
    path = "/synthetic/config",
    tag = "synthetic",
    request_body = crate::dto::synthetic::SyntheticConfigResponse,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Config updated", body = crate::dto::synthetic::SyntheticConfigResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn update_synthetic_config() {}

/// Test synthetic request
#[utoipa::path(
    post,
    path = "/synthetic/test",
    tag = "synthetic",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Test result"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn test_synthetic() {}

// ============================================================
// Router
// ============================================================

/// Build OpenAPI documentation routes.
///
/// Routes:
/// - `GET /swagger-ui/` - Swagger UI
/// - `GET /api-docs/openapi.json` - OpenAPI JSON specification
pub fn openapi_routes() -> SwaggerUi {
    SwaggerUi::new("/swagger-ui")
        .url("/api-docs/openapi.json", ApiDoc::openapi())
}
