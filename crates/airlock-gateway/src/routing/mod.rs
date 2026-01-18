//! Route configuration and target selection.
//!
//! This module handles:
//! - Selecting routing targets based on strategy (single, fallback, weighted, round_robin)
//! - Complete route configuration parsing (guardrails, prompt, transform, cache, logging)
//!
//! Types are shared from `orthic-route-protocol` for consistency between gateway and console.
//!
//! Note: Authentication and route resolution logic is in `pipeline::handlers::auth`.

mod config;
pub mod key_selector;
mod target;

// Re-export all shared types from orthic-route-protocol (via config.rs)
pub use config::{
    // Main config types
    ParsedRouteConfig,
    // Routing types
    BackoffStrategy, ProtocolRoutingConfig, RetryConfig, RoutingStrategy, RoutingTarget,
    SemanticIntent, SemanticRoutingConfig, SemanticTarget, SmartConstraints, SmartOptimizeFor,
    SmartRoutingConfig,
    // Quota types
    BudgetAction, BudgetConfig, ConcurrencyConfig, QuotaConfig,
    // Guardrails types
    AzureModerationConfig, ContentCategory, ContentFilterAction, ContentFilterConfig,
    CustomGuardrail, CustomGuardrailAction, CustomModerationConfig, CustomOutputGuardrail,
    CustomPiiPattern, GuardrailResponseConfig, GuardrailsConfig, InjectionAction, InjectionConfig,
    InputGuardrails, ModerationAction, ModerationConfig, ModerationProvider,
    OpenAiModerationConfig, OutputGuardrails, OutputPiiAction, OutputPiiConfig, PiiAction,
    PiiConfig, PiiType, SensitiveWordCategory, SensitiveWordsAction, SensitiveWordsConfig,
    // Prompt types
    PromptConfig, PromptExample, PromptRole, SystemPromptConfig, SystemPromptMode,
    // Transform types
    MessagesConfig, ParamConstraints, RangeConstraint, RequestParams, RequestTransform,
    ResponseTransform, TransformConfig, TruncateStrategy,
    // Cache types
    CacheConfig, CacheExclude, CacheExcludeConditions, ExactCacheConfig, PineconeConfig,
    QdrantConfig, SemanticCacheConfig, VectorStore,
    // Logging types
    LogLevel, LoggingConfig, RecordConfig, RedactConfig, SamplingConfig, SamplingRule,
};

pub use target::{ResolvedTarget, RoutingConfig};
pub use key_selector::ProviderKeySelector;

// Re-export RouteAuthContext from auth handler
pub use crate::pipeline::handlers::RouteAuthContext;
