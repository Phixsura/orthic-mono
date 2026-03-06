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
//! - ChatLogService, PiiRuleService
//! - FeedbackService (Helicone-style user feedback)
//! - PricingService (LLM model pricing management)

mod alert;
mod api_key;
mod audit_log;
mod billing;
mod cache_invalidator;
mod chat_log;
mod currency;
mod dashboard;
mod encryption_helper;
mod feedback;
mod metrics;
mod pii_rule;
mod pricing;
mod provider;
mod provider_key;
mod route;
mod session;
mod user_mgmt;
mod webhook;

pub use api_key::{
    ApiKeyService, CreateApiKeyParams, ListApiKeysQuery, PaginatedApiKeys, UpdateApiKeyParams,
};
pub use billing::{
    BillingService, BudgetStatus, CreditAccountInfo, InvoiceQuery, InvoiceSummary,
    PaginatedInvoices, PaginatedTransactions, TopupParams, TransactionInfo, TransactionQuery,
};
pub use currency::{ConversionResult, CurrencyInfo, CurrencyService, ExchangeRates};
pub use metrics::{
    FilterValue, MetricCategory, MetricInfo, MetricMetadata, MetricRegistry, MetricType,
    MetricsQueryRequest, PromQLBuilder, TimeRange,
};
pub use provider::{
    CreateProviderParams, ListProvidersQuery, PaginatedProviders, ProviderService,
    UpdateProviderParams,
};
pub use provider_key::{CreateProviderKeyParams, ProviderKeyService, UpdateProviderKeyParams};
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
    PaginatedChatLogs, PaginatedSessions, SessionDetailInfo, SessionInfo, ToolUsageInfo,
};
pub use feedback::{
    FeedbackInfo, FeedbackService, FeedbackStatsInfo, FeedbackStatsQuery, FeedbackSummary,
    ListFeedbackQuery, PaginatedFeedback, SubmitFeedbackParams,
};
pub use pii_rule::{
    CreatePiiRuleParams, ListPiiRulesQuery, PiiRuleInfo, PiiRuleService, PiiRulesList,
    UpdatePiiRuleParams,
};

// Pricing management
pub use pricing::{PricingInfo, PricingService, SyncError, SyncResult, UpsertPricingParams};

// Cache invalidation (Console → Gateway)
pub use cache_invalidator::{CacheInvalidator, InvalidationStats};

// Dashboard management
pub use dashboard::{
    CreateDashboardParams, CreateDashboardProjectParams, DashboardService, ListDashboardsQuery,
    UpdateDashboardParams, UpdateDashboardProjectParams,
};

// User management
pub use user_mgmt::{InviteInfo, MemberInfo, UserMgmtService};

// Alert management
pub use alert::AlertService;

// Audit log management
pub use audit_log::{AuditLogInfo, AuditLogService, ListAuditLogsQuery, PaginatedAuditLogs};
pub use session::{SessionMessages, SessionService};

/// Convert StorageError to ConsoleError with proper HTTP status codes.
///
/// Shared by all services to ensure consistent error mapping:
/// - NotFound → 404
/// - Invalid/Conflict → 400
/// - Other → 500
pub(crate) fn map_storage_error(err: orthic_storage::StorageError) -> crate::error::ConsoleError {
    use orthic_storage::StorageError;
    match &err {
        StorageError::NotFound(entity) => crate::error::ConsoleError::not_found(entity),
        StorageError::Invalid(msg) => crate::error::ConsoleError::validation_error(msg.clone()),
        StorageError::Conflict(msg) => crate::error::ConsoleError::validation_error(msg.clone()),
        _ => crate::error::ConsoleError::internal(err.to_string()),
    }
}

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
