//! Data Transfer Objects for orthic-console.
//!
//! DTOs define the request/response structures for the API.
//! They are separate from domain models to allow for:
//! - API versioning
//! - Field validation
//! - Serialization customization

mod api_key;
mod billing;
pub mod chat_log;
pub mod feedback;
pub mod pii_rule;
mod provider;
mod provider_key;
mod route;
pub mod settings;
pub mod synthetic;
mod webhook;

pub use api_key::{
    ApiKeyListResponse, ApiKeyResponse, ApiKeyWithSecretResponse, CreateApiKeyRequest,
    ListApiKeysParams, UpdateApiKeyRequest,
};
pub use billing::{
    CreditAccountResponse, InvoiceListResponse, InvoiceQueryParams, InvoiceResponse, TopupRequest,
    TopupResponse, TransactionListResponse, TransactionQueryParams, TransactionResponse,
};
pub use provider::{
    BatchUpdateModelsRequest, CreateProviderRequest, CustomHeader, ListModelsResponse,
    ListPersistedModelsParams, ListPersistedModelsResponse, ListProvidersParams, ModelInfo,
    ProviderListResponse, ProviderModelResponse, ProviderResponse, RefreshModelsResponse,
    TestConnectionRequest, TestConnectionResponse, UpdateModelRequest, UpdateProviderRequest,
};
pub use route::{
    CopyRouteConfigRequest, CreateRouteConfigRequest, CreateRouteRequest, ListRoutesParams,
    RouteConfigResponse, RouteListResponse, RouteResponse, RouteSummaryResponse,
    RouteWithConfigsResponse, UpdateRouteConfigRequest, UpdateRouteRequest,
};
pub use webhook::{
    CreateWebhookRequest, DeliveryListResponse, DeliveryResponse, ListDeliveriesParams,
    ListWebhooksParams, TestWebhookResponse, UpdateWebhookRequest, WebhookListResponse,
    WebhookResponse, WebhookWithSecretResponse,
};
pub use provider_key::{
    CreateProviderKeyRequest, HealthStatusDto, KeySelectionModeDto, ProviderKeyListResponse,
    ProviderKeyResponse, ProviderKeyWithSecretResponse, RotateProviderKeyRequest,
    UpdateKeySelectionRequest, UpdateProviderKeyRequest,
};
