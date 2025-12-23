//! Request processing pipeline.
//!
//! ## Architecture
//!
//! The pipeline uses a DAG-based architecture:
//!
//! ```text
//! Phase: PreRequest (sequential)
//!   ├── AuthStep: [AuthHandler]
//!   ├── TokenizerStep: [TokenizerHandler]
//!   ├── QuotaStep: [QuotaHandler]
//!   └── CreditStep: [CreditHandler]
//!
//! Phase: PostResponse (sequential)
//!   ├── BillingStep: [BillingHandler]
//!   └── UsageStep: [UsageHandler]
//!
//! Phase: ErrorHandling (sequential)
//!   ├── QuotaRollbackStep: [QuotaRollbackHandler]
//!   └── UsageErrorStep: [UsageErrorHandler]
//! ```
//!
//! ## Modules
//!
//! - `dag` - DAG pipeline framework
//! - `handlers` - Concrete handler implementations
//! - `pipeline_processor` - Main processor using DAG architecture

pub mod dag;
pub mod handlers;

mod context;
mod headers;
mod pipeline_processor;
mod tokenizer;

// Re-export DAG framework
pub use dag::{
    BoxHandler, Execution, Handler, HandlerResult, OrthicError, Phase, Pipeline, PipelineBuilder,
    PipelineContext, Step,
};

// Re-export handlers
pub use handlers::{
    AuditHandler, AuthHandler, BillingHandler, CreditHandler, FilterConfig, FilterHandler,
    FilterMode, NoopRateLimiter, QuotaHandler, QuotaRollbackHandler, RateLimitHandler,
    TokenizerHandler, UsageErrorHandler, UsageHandler,
};

// Re-export main processor
pub use pipeline_processor::{PipelineConfig, PipelineProcessor, SettingsStoreType};

// Legacy exports (for backward compatibility)
pub use context::{RequestContext, RequestMetadata};
pub use headers::{header_names, ResponseHeaders};
pub use tokenizer::Tokenizer;
