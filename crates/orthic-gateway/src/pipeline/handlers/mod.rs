//! Pipeline handlers for request processing.
//!
//! Each handler implements the `Handler` trait and performs a specific task:
//!
//! - `AuthHandler` - API key authentication and endpoint resolution
//! - `SignatureHandler` - Request signature verification (HMAC-SHA256)
//! - `QuotaHandler` - RPM/TPM/TPD quota checking
//! - `CreditHandler` - Credit balance checking for Platform mode
//! - `TokenizerHandler` - Token counting for billing
//! - `BillingHandler` - Credit deduction and BYOK fee calculation
//! - `UsageHandler` - Usage recording to database
//! - `AuditHandler` - Audit logging
//! - `InputGuardrailHandler` - RouteConfig-based input security checks
//! - `OutputGuardrailHandler` - RouteConfig-based output security checks
//! - `PromptHandler` - System prompt injection
//! - `TransformHandler` - Request/response transformation

mod audit;
mod auth;
mod billing;
mod budget;
mod cache;
mod credit;
mod guardrails;
mod injection;
mod liability;
mod prompt;
pub mod provider_key;
mod quota;
mod signature;
mod token_limit;
mod tokenizer;
mod transform;
mod usage;

pub use audit::AuditHandler;
pub use auth::{AuthHandler, RouteAuthContext};
pub use billing::BillingHandler;
pub use budget::{BudgetHandler, BudgetStatus};
pub use cache::{
    redis_backend, CacheBackend, CacheLookupHandler, CacheStoreHandler, CachedResponse, RedisCache,
    TieredCache, TieredCacheStats,
};
pub use credit::CreditHandler;
pub use guardrails::{
    GuardrailCheckResult, GuardrailFinding, InputGuardrailHandler, OutputGuardrailHandler,
    WebhookClient, WebhookError, WebhookFinding, WebhookRequest, WebhookResponse,
};
pub use injection::InjectionHandler;
pub use liability::LiabilityHandler;
pub use prompt::PromptHandler;
pub use provider_key::ProviderKeyHandler;
pub use quota::{QuotaHandler, QuotaRollbackHandler};
pub use signature::{NonceCache, SignatureHandler};
pub use token_limit::TokenLimitHandler;
pub use tokenizer::TokenizerHandler;
pub use transform::{
    apply_stored_request_transforms, apply_stored_response_transforms, RequestTransformHandler,
    ResponseTransformHandler,
};
pub use usage::UsageHandler;

#[cfg(test)]
pub(crate) mod test_helpers;
