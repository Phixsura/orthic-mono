//! Pipeline handlers for request processing.
//!
//! Each handler implements the `Handler` trait and performs a specific task:
//!
//! - `AuthHandler` - API key authentication and endpoint resolution
//! - `QuotaHandler` - RPM/TPM/TPD quota checking
//! - `CreditHandler` - Credit balance checking for Platform mode
//! - `TokenizerHandler` - Token counting for billing
//! - `BillingHandler` - Credit deduction and BYOK fee calculation
//! - `UsageHandler` - Usage recording to database
//! - `AuditHandler` - Audit logging
//! - `FilterHandler` - Content filtering (PII, injection detection)
//! - `RateLimitHandler` - Rate limiting

mod audit;
mod auth;
mod billing;
mod credit;
mod filter;
mod quota;
mod ratelimit;
mod tokenizer;
mod usage;

pub use audit::AuditHandler;
pub use auth::AuthHandler;
pub use billing::BillingHandler;
pub use credit::CreditHandler;
pub use filter::{FilterConfig, FilterHandler, FilterMode};
pub use quota::{QuotaHandler, QuotaRollbackHandler};
pub use ratelimit::{NoopRateLimiter, RateLimitHandler};
pub use tokenizer::TokenizerHandler;
pub use usage::{UsageErrorHandler, UsageHandler};
