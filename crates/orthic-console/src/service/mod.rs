//! Business logic services for orthic-console.
//!
//! Services encapsulate business logic and data access,
//! keeping API handlers thin and focused on HTTP concerns.
//!
//! Implemented:
//! - M2: ApiKeyService
//! - M3: EndpointService
//! - M4: ProviderService
//! - M5: UsageService
//! - M6: BillingService
//! - M7: WebhookService
//! - M8: ChatLogService, PiiRuleService, SettingsService

mod api_key;
mod billing;
mod chat_log;
mod endpoint;
mod pii_rule;
mod provider;
mod settings;
mod usage;
mod webhook;

pub use api_key::{
    ApiKeyService, CreateApiKeyParams, ListApiKeysQuery, PaginatedApiKeys, UpdateApiKeyParams,
};
pub use billing::{
    BillingService, CreditAccountInfo, InvoiceQuery, InvoiceSummary, PaginatedInvoices,
    PaginatedTransactions, TopupParams, TransactionInfo, TransactionQuery,
};
pub use endpoint::{
    CreateEndpointParams, EndpointService, ListEndpointsQuery, PaginatedEndpoints,
    UpdateEndpointParams,
};
pub use provider::{
    CreateProviderParams, ListProvidersQuery, PaginatedProviders, ProviderService,
    UpdateProviderParams,
};
pub use usage::{
    ApiKeyUsage, EndpointUsage, ModelUsage, PaginatedApiKeyUsage, PaginatedEndpointUsage,
    UsageDataPoint, UsageOverview, UsageQuery, UsageService,
};
pub use webhook::{
    CreateWebhookParams, DeliveryInfo, ListDeliveriesQuery, ListWebhooksQuery,
    PaginatedDeliveries, PaginatedWebhooks, TestWebhookResult, UpdateWebhookParams, WebhookInfo,
    WebhookService,
};

// M8: Chat logs, PII rules, Settings
pub use chat_log::{
    ChatLogInfo, ChatLogService, ChatLogStatsInfo, ChatLogStatsQuery, ListChatLogsQuery,
    PaginatedChatLogs,
};
pub use pii_rule::{
    CreatePiiRuleParams, ListPiiRulesQuery, PiiRuleInfo, PiiRuleService, PiiRulesList,
    UpdatePiiRuleParams,
};
pub use settings::{
    AuditLogEntryInfo, AuditLogQuery, BatchGetParams, GetValueQuery, InheritanceEntryInfo,
    ListDefinitionsQuery, SetValueParams, SettingDefinitionInfo, SettingValueWithSource,
    SettingsService,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_endpoints_query_defaults() {
        let query = ListEndpointsQuery::default();
        assert!(query.enabled.is_none());
        assert!(query.provider_id.is_none());
        assert!(query.model_contains.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_update_endpoint_params_defaults() {
        let params = UpdateEndpointParams::default();
        assert!(params.name.is_none());
        assert!(params.rpm_limit.is_none());
        assert!(params.tpm_limit.is_none());
        assert!(params.pii_action.is_none());
        assert!(params.enabled.is_none());
    }
}
