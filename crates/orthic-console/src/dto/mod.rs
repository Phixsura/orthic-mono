//! Data Transfer Objects for orthic-console.
//!
//! DTOs define the request/response structures for the API.
//! They are separate from domain models to allow for:
//! - API versioning
//! - Field validation
//! - Serialization customization
//!
//! Implemented:
//! - M2: API Key DTOs
//! - M3: Endpoint DTOs
//! - M4: Provider DTOs
//! - M5: Usage DTOs
//! - M6: Billing DTOs
//! - M7: Webhook DTOs
//! - M8: Chat Log, PII Rule, Settings DTOs (migration)

mod api_key;
mod billing;
pub mod chat_log;
mod endpoint;
pub mod pii_rule;
mod provider;
pub mod settings;
mod usage;
mod webhook;

pub use api_key::{
    ApiKeyListResponse, ApiKeyResponse, ApiKeyWithSecretResponse, CreateApiKeyRequest,
    ListApiKeysParams, UpdateApiKeyRequest,
};
pub use billing::{
    CreditAccountResponse, InvoiceListResponse, InvoiceQueryParams, InvoiceResponse,
    TopupRequest, TopupResponse, TransactionListResponse, TransactionQueryParams,
    TransactionResponse,
};
pub use endpoint::{
    CreateEndpointRequest, EndpointListResponse, EndpointResponse, ListEndpointsParams,
    UpdateEndpointRequest,
};
pub use provider::{
    CreateProviderRequest, ListProvidersParams, ProviderListResponse, ProviderResponse,
    UpdateProviderRequest,
};
pub use usage::{
    ApiKeyUsageListResponse, ApiKeyUsageResponse, EndpointUsageListResponse,
    EndpointUsageResponse, ModelUsageListResponse, ModelUsageResponse, RealtimeQueryParams,
    TimeSeriesQueryParams, TimeSeriesResponse, UsageDataPointResponse, UsageOverviewResponse,
    UsageQueryParams,
};
pub use webhook::{
    CreateWebhookRequest, DeliveryListResponse, DeliveryResponse, ListDeliveriesParams,
    ListWebhooksParams, TestWebhookResponse, UpdateWebhookRequest, WebhookListResponse,
    WebhookResponse, WebhookWithSecretResponse,
};
