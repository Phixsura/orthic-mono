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
        (name = "usage", description = "Usage statistics"),
        (name = "billing", description = "Billing and credits"),
        (name = "webhooks", description = "Webhook management"),
        (name = "chat-logs", description = "Chat log queries"),
        (name = "pii-rules", description = "PII detection rules"),
        (name = "settings", description = "Settings management")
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
        // Usage routes
        get_usage_overview,
        get_usage_timeseries,
        get_usage_by_api_key,
        get_usage_by_route,
        get_usage_by_model,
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
        // Settings routes
        list_settings,
        get_setting,
        update_setting,
    ),
    components(
        schemas(
            // Health
            crate::api::HealthResponse,
            crate::api::ReadyResponse,
            crate::api::DatabaseStatus,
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
            // Routes
            RouteResponse,
            RouteListResponse,
            CreateRouteRequest,
            UpdateRouteRequest,
            // Usage
            UsageOverviewResponse,
            TimeSeriesResponse,
            UsageDataPointResponse,
            ApiKeyUsageResponse,
            ApiKeyUsageListResponse,
            RouteUsageResponse,
            RouteUsageListResponse,
            ModelUsageResponse,
            ModelUsageListResponse,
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        (status = 201, description = "Route created", body = RouteResponse),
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        (status = 200, description = "Route details", body = RouteResponse),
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
        (status = 200, description = "Route updated", body = RouteResponse),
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
// Usage Path Operations
// ============================================================

/// Get usage overview
#[utoipa::path(
    get,
    path = "/usage/overview",
    tag = "usage",
    params(
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Usage overview", body = UsageOverviewResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_usage_overview() {}

/// Get usage time series
#[utoipa::path(
    get,
    path = "/usage/timeseries",
    tag = "usage",
    params(
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601)"),
        ("granularity" = Option<String>, Query, description = "Granularity (hour/day/week/month)")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Usage time series", body = TimeSeriesResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_usage_timeseries() {}

/// Get usage by API key
#[utoipa::path(
    get,
    path = "/usage/by-api-key",
    tag = "usage",
    params(
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Usage by API key", body = ApiKeyUsageListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_usage_by_api_key() {}

/// Get usage by route
#[utoipa::path(
    get,
    path = "/usage/by-route",
    tag = "usage",
    params(
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Usage by route", body = RouteUsageListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_usage_by_route() {}

/// Get usage by model
#[utoipa::path(
    get,
    path = "/usage/by-model",
    tag = "usage",
    params(
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Usage by model", body = ModelUsageListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn get_usage_by_model() {}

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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of chat logs"),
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
        (status = 200, description = "Chat log details"),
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
        ("page" = Option<i32>, Query, description = "Page number"),
        ("per_page" = Option<i32>, Query, description = "Items per page")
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
// Settings Path Operations
// ============================================================

/// List settings
#[utoipa::path(
    get,
    path = "/settings",
    tag = "settings",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List of settings"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
async fn list_settings() {}

/// Get setting by key
#[utoipa::path(
    get,
    path = "/settings/{key}",
    tag = "settings",
    params(("key" = String, Path, description = "Setting key")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Setting value"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn get_setting() {}

/// Update setting
#[utoipa::path(
    put,
    path = "/settings/{key}",
    tag = "settings",
    params(("key" = String, Path, description = "Setting key")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Setting updated"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    )
)]
async fn update_setting() {}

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
