//! Route configuration types for Gateway execution.
//!
//! This module re-exports all shared types from `orthic-route-protocol`.
//! The protocol types handle all configuration needs including defaults via serde.

// =============================================================================
// Re-export all shared types from orthic-route-protocol
// =============================================================================

// Routing types
pub use orthic_route_protocol::{
    BackoffStrategy, RetryConfig, RoutingConfig as ProtocolRoutingConfig, RoutingStrategy,
    RoutingTarget, SemanticIntent, SemanticRoutingConfig, SemanticTarget, SmartConstraints,
    SmartOptimizeFor, SmartRoutingConfig,
};

// Quota types
pub use orthic_route_protocol::{
    BudgetAction, BudgetConfig, ConcurrencyConfig, DegradeConfig, QuotaConfig,
};

// Guardrails types
pub use orthic_route_protocol::{
    AzureModerationConfig, ContentCategory, ContentFilterAction, ContentFilterConfig,
    CustomGuardrail, CustomGuardrailAction, CustomLiabilityPattern, CustomModerationConfig,
    CustomOutputGuardrail, CustomPiiPattern, GuardrailResponseConfig, GuardrailsConfig,
    InjectionAction, InjectionConfig, InputGuardrails, LiabilityAction, LiabilityConfig,
    LiabilityRiskLevel, LiabilityType, ModerationAction, ModerationConfig, ModerationProvider,
    OpenAiModerationConfig, OutputGuardrails, OutputPiiAction, OutputPiiConfig, PiiAction,
    PiiConfig, PiiRedactionMode, PiiType, SensitiveWordCategory, SensitiveWordsAction,
    SensitiveWordsConfig,
};

// Prompt types
pub use orthic_route_protocol::{
    PromptConfig, PromptExample, PromptRole, SystemPromptConfig, SystemPromptMode,
};

// Transform types
pub use orthic_route_protocol::{
    DisclaimerCondition, DisclaimerConfig, DisclaimerPosition, DisclaimerType, MessagesConfig,
    ParamConstraints, RangeConstraint, RequestParams, RequestTransform, ResponseTransform,
    TransformConfig, TruncateStrategy,
};

// Cache types
pub use orthic_route_protocol::{
    CacheConfig, CacheExclude, CacheExcludeConditions, ExactCacheConfig, PineconeConfig,
    QdrantConfig, SemanticCacheConfig, VectorStore,
};

// Logging types
pub use orthic_route_protocol::{
    LogLevel, LoggingConfig, RecordConfig, RedactConfig, SamplingConfig, SamplingRule,
};

// Policy types
pub use orthic_route_protocol::{PolicyAction, PolicyCondition, PolicyConfig, PolicyRule};

// Main config type
pub use orthic_route_protocol::ParsedRouteConfig;
