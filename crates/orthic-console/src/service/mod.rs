//! Business logic services for orthic-console.
//!
//! Services encapsulate business logic and data access,
//! keeping API handlers thin and focused on HTTP concerns.
//!
//! Implemented:
//! - ApiKeyService
//! - RouteService
//! - ProviderService
//! - BillingService
//! - WebhookService
//! - ChatLogService, PiiRuleService, SettingsService
//! - FeedbackService (Helicone-style user feedback)
//! - PricingService (LLM model pricing management)

mod api_key;
mod billing;
mod chat_log;
mod currency;
mod feedback;
mod metrics;
mod pii_rule;
mod pricing;
mod provider;
mod provider_key;
mod route;
mod settings;
mod webhook;

pub use api_key::{
    ApiKeyService, CreateApiKeyParams, ListApiKeysQuery, PaginatedApiKeys, UpdateApiKeyParams,
};
pub use billing::{
    BillingService, CreditAccountInfo, InvoiceQuery, InvoiceSummary, PaginatedInvoices,
    PaginatedTransactions, TopupParams, TransactionInfo, TransactionQuery,
};
pub use currency::{ConversionResult, CurrencyInfo, CurrencyService, ExchangeRates};
pub use metrics::{
    FilterValue, MetricMetadata, MetricRegistry, MetricType, MetricsQueryRequest, PromQLBuilder,
    TimeRange,
};
pub use provider::{
    CreateProviderParams, ListProvidersQuery, PaginatedProviders, ProviderService,
    UpdateProviderParams,
};
pub use provider_key::{
    CreateProviderKeyParams, ProviderKeyService, UpdateProviderKeyParams,
};
pub use route::{
    CreateRouteConfigParams, CreateRouteParams, ListRoutesQuery, PaginatedRoutes, RouteService,
    RouteWithConfigs, UpdateRouteConfigParams, UpdateRouteParams,
};
pub use webhook::{
    CreateWebhookParams, DeliveryInfo, ListDeliveriesQuery, ListWebhooksQuery, PaginatedDeliveries,
    PaginatedWebhooks, TestWebhookResult, UpdateWebhookParams, WebhookInfo, WebhookService,
};

// M8: Chat logs, PII rules, Settings, Feedback
pub use chat_log::{
    ChatLogInfo, ChatLogService, ChatLogStatsInfo, ChatLogStatsQuery, ListChatLogsQuery,
    PaginatedChatLogs, ToolUsageInfo,
};
pub use feedback::{
    FeedbackInfo, FeedbackService, FeedbackStatsInfo, FeedbackStatsQuery, FeedbackSummary,
    ListFeedbackQuery, PaginatedFeedback, SubmitFeedbackParams,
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

// Pricing management
pub use pricing::{PricingInfo, PricingService, SyncError, SyncResult, UpsertPricingParams};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_routes_query_defaults() {
        let query = ListRoutesQuery::default();
        assert!(query.enabled.is_none());
        assert!(query.name_contains.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }
}
