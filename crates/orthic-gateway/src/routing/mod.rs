//! Route configuration and target selection.
//!
//! This module handles:
//! - Selecting routing targets based on strategy (single, fallback, weighted, round_robin, smart)
//! - Smart routing with provider metrics tracking (cost, latency, quality optimization)
//! - Complete route configuration parsing (guardrails, prompt, transform, cache, logging)
//!
//! Types are shared from `orthic-route-protocol` for consistency between gateway and console.
//!
//! Note: Authentication and route resolution logic is in `pipeline::handlers::auth`.

mod config;
pub mod key_selector;
pub mod smart;
mod target;

// Re-export all shared types from orthic-route-protocol (via config.rs)
pub use config::{
    // Guardrails types
    AzureModerationConfig,
    // Routing types
    BackoffStrategy,
    // Quota types
    BudgetAction,
    BudgetConfig,
    // Cache types
    CacheConfig,
    CacheExclude,
    CacheExcludeConditions,
    ConcurrencyConfig,
    ContentCategory,
    ContentFilterAction,
    ContentFilterConfig,
    CustomGuardrail,
    CustomGuardrailAction,
    CustomLiabilityPattern,
    CustomModerationConfig,
    CustomOutputGuardrail,
    CustomPiiPattern,
    DegradeConfig,
    // Transform types
    DisclaimerCondition,
    DisclaimerConfig,
    DisclaimerPosition,
    DisclaimerType,
    ExactCacheConfig,
    GuardrailResponseConfig,
    GuardrailsConfig,
    InjectionAction,
    InjectionConfig,
    InputGuardrails,
    LiabilityAction,
    LiabilityConfig,
    LiabilityRiskLevel,
    LiabilityType,
    // Logging types
    LogLevel,
    LoggingConfig,
    MessagesConfig,
    ModerationAction,
    ModerationConfig,
    ModerationProvider,
    OpenAiModerationConfig,
    OutputGuardrails,
    OutputPiiAction,
    OutputPiiConfig,
    ParamConstraints,
    // Main config types
    ParsedRouteConfig,
    PiiAction,
    PiiConfig,
    PiiRedactionMode,
    PiiType,
    PineconeConfig,
    // Policy types
    PolicyAction,
    PolicyCondition,
    PolicyConfig,
    PolicyRule,
    // Prompt types
    PromptConfig,
    PromptExample,
    PromptRole,
    ProtocolRoutingConfig,
    QdrantConfig,
    QuotaConfig,
    RangeConstraint,
    RecordConfig,
    RedactConfig,
    RequestParams,
    RequestTransform,
    ResponseTransform,
    RetryConfig,
    RoutingStrategy,
    RoutingTarget,
    SamplingConfig,
    SamplingRule,
    SemanticCacheConfig,
    SemanticIntent,
    SemanticRoutingConfig,
    SemanticTarget,
    SensitiveWordCategory,
    SensitiveWordsAction,
    SensitiveWordsConfig,
    SmartConstraints,
    SmartOptimizeFor,
    SmartRoutingConfig,
    SystemPromptConfig,
    SystemPromptMode,
    TransformConfig,
    TruncateStrategy,
    VectorStore,
};

pub use key_selector::ProviderKeySelector;
pub use smart::{MetricsSnapshot, ProviderMetrics};
pub use target::{ResolvedTarget, RoutingConfig};

// Re-export RouteAuthContext from auth handler
pub use crate::pipeline::handlers::RouteAuthContext;
