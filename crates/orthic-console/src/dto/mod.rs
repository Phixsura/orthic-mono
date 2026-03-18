//! Data Transfer Objects for orthic-console.
//!
//! DTOs define the request/response structures for the API.
//! They are separate from domain models to allow for:
//! - API versioning
//! - Field validation
//! - Serialization customization

pub mod alerts;
mod api_key;
pub mod audit_log;
mod billing;
pub mod budget;
pub mod chat_log;
mod dashboard;
pub mod feedback;
pub mod model_catalog;
pub mod pii_rule;
pub mod playground_session;
pub mod prompt_template;
mod provider;
mod provider_key;
mod route;
pub mod session;
pub mod synthetic;
pub mod user_mgmt;
mod webhook;

pub use api_key::{
    ApiKeyListResponse, ApiKeyResponse, ApiKeyWithSecretResponse, CreateApiKeyRequest,
    ListApiKeysParams, UpdateApiKeyRequest,
};
pub use budget::{ApiKeyQuotaSummary, BudgetOverviewResponse, RouteBudgetSummary};
pub use billing::{
    CreditAccountResponse, InvoiceListResponse, InvoiceQueryParams, InvoiceResponse, TopupRequest,
    TopupResponse, TransactionListResponse, TransactionQueryParams, TransactionResponse,
};
pub use dashboard::{
    CreateDashboardProjectRequest, CreateDashboardRequest, CreateVersionRequest,
    DashboardListResponse, DashboardProjectListResponse, DashboardProjectResponse,
    DashboardResponse, DashboardSummaryResponse, DashboardVersionListItem,
    DashboardVersionListResponse, DashboardVersionResponse, DuplicateDashboardRequest,
    ExportDashboardResponse, ImportGrafanaDashboardRequest, ListDashboardsParams,
    ListVersionsParams, RestoreVersionRequest, UpdateDashboardProjectRequest,
    UpdateDashboardRequest,
};
pub use provider::{
    BatchUpdateModelsRequest, CreateProviderRequest, CustomHeader, ListModelsResponse,
    ListPersistedModelsParams, ListPersistedModelsResponse, ListProvidersParams, ModelInfo,
    ProviderListResponse, ProviderModelResponse, ProviderResponse, RefreshModelsResponse,
    TestConnectionRequest, TestConnectionResponse, UpdateModelRequest, UpdateProviderRequest,
};
pub use provider_key::{
    CreateProviderKeyRequest, HealthStatusDto, KeySelectionModeDto, ProviderKeyListResponse,
    ProviderKeyResponse, ProviderKeyWithSecretResponse, RotateProviderKeyRequest,
    UpdateKeySelectionRequest, UpdateProviderKeyRequest,
};
pub use route::{
    CopyRouteConfigRequest, CreateRouteConfigRequest, CreateRouteRequest, ListRoutesParams,
    RouteConfigResponse, RouteFeatures, RouteListResponse, RouteResponse, RouteSummaryResponse,
    RouteWithConfigsResponse, UpdateRouteConfigRequest, UpdateRouteRequest,
};
pub use webhook::{
    CreateWebhookRequest, DeliveryListResponse, DeliveryResponse, ListDeliveriesParams,
    ListWebhooksParams, TestWebhookResponse, UpdateWebhookRequest, WebhookListResponse,
    WebhookResponse, WebhookWithSecretResponse,
};
pub use playground_session::{
    CreatePlaygroundSessionRequest, ListPlaygroundSessionsParams, PlaygroundSessionListResponse,
    PlaygroundSessionResponse, PlaygroundSessionSummaryResponse, UpdatePlaygroundSessionRequest,
};
pub use prompt_template::{
    CreatePromptTemplateRequest, ListPromptTemplatesParams, PromptTemplateListResponse,
    PromptTemplateResponse, PromptTemplateSummaryResponse, PromptTemplateTagsResponse,
    PromptTemplateVersionListResponse, TestPromptTemplateRequest, TestPromptTemplateResponse,
    UpdatePromptTemplateRequest,
};

// ============================================================
// Shared Pagination Helpers
// ============================================================

/// Maximum items per page for list endpoints.
pub const MAX_PER_PAGE: i64 = 500;

/// Default items per page for list endpoints.
pub const DEFAULT_PER_PAGE: i64 = 20;

/// Normalize pagination parameters to safe defaults.
///
/// - `page` defaults to 1, clamped to >= 1
/// - `per_page` defaults to 20, clamped to 1..=MAX_PER_PAGE
pub fn normalize_pagination(page: Option<i64>, per_page: Option<i64>) -> (i64, i64) {
    let page = page.unwrap_or(1).max(1);
    let per_page = per_page.unwrap_or(DEFAULT_PER_PAGE).clamp(1, MAX_PER_PAGE);
    (page, per_page)
}
