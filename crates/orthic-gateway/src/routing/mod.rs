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
    // Main config types
    ParsedRouteConfig,
    // Routing types
    BackoffStrategy, ProtocolRoutingConfig, RetryConfig, RoutingStrategy, RoutingTarget,
    SemanticIntent, SemanticRoutingConfig, SemanticTarget, SmartConstraints, SmartOptimizeFor,
    SmartRoutingConfig,
    // Quota types
    BudgetAction, BudgetConfig, ConcurrencyConfig, DegradeConfig, QuotaConfig,
    // Guardrails types
    AzureModerationConfig, ContentCategory, ContentFilterAction, ContentFilterConfig,
    CustomGuardrail, CustomGuardrailAction, CustomLiabilityPattern, CustomModerationConfig,
    CustomOutputGuardrail, CustomPiiPattern, GuardrailResponseConfig, GuardrailsConfig,
    InjectionAction, InjectionConfig, InputGuardrails, LiabilityAction, LiabilityConfig,
    LiabilityRiskLevel, LiabilityType, ModerationAction, ModerationConfig, ModerationProvider,
    OpenAiModerationConfig, OutputGuardrails, OutputPiiAction, OutputPiiConfig, PiiAction,
    PiiConfig, PiiRedactionMode, PiiType, SensitiveWordCategory, SensitiveWordsAction,
    SensitiveWordsConfig,
    // Prompt types
    PromptConfig, PromptExample, PromptRole, SystemPromptConfig, SystemPromptMode,
    // Transform types
    DisclaimerCondition, DisclaimerConfig, DisclaimerPosition, DisclaimerType, MessagesConfig,
    ParamConstraints, RangeConstraint, RequestParams, RequestTransform, ResponseTransform,
    TransformConfig, TruncateStrategy,
    // Cache types
    CacheConfig, CacheExclude, CacheExcludeConditions, ExactCacheConfig, PineconeConfig,
    QdrantConfig, SemanticCacheConfig, VectorStore,
    // Logging types
    LogLevel, LoggingConfig, RecordConfig, RedactConfig, SamplingConfig, SamplingRule,
    // Policy types
    PolicyAction, PolicyCondition, PolicyConfig, PolicyRule,
};

pub use target::{ResolvedTarget, RoutingConfig};
pub use key_selector::ProviderKeySelector;
pub use smart::{MetricsSnapshot, ProviderMetrics};

// Re-export RouteAuthContext from auth handler
pub use crate::pipeline::handlers::RouteAuthContext;
