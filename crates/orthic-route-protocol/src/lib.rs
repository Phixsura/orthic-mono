//! Shared route configuration protocol types for Orthic.
//!
//! This crate defines the YAML configuration protocol used by both:
//! - `orthic-gateway`: Parses and executes route configurations
//! - `orthic-console`: Validates and stores route configurations
//!
//! By sharing these types, both services are guaranteed to use the same schema.
//!
//! # Design Principles
//!
//! - **User-driven**: All fields are optional (`Option<T>`) with no server-side defaults.
//!   The frontend/user controls all configuration values.
//! - **Complete protocol**: Covers all 7 major config sections: routing, quota,
//!   guardrails, prompt, transform, cache, and logging.
//! - **Serialization**: Uses serde with YAML and JSON support, snake_case naming.
//!
//! # Example
//!
//! ```rust
//! use orthic_route_protocol::ParsedRouteConfig;
//!
//! let yaml = r#"
//! routing:
//!   strategy: fallback
//!   targets:
//!     - provider: openai
//!       model: gpt-4o
//!       priority: 1
//!     - provider: anthropic
//!       model: claude-3-5-sonnet
//!       priority: 2
//!
//! quota:
//!   rpm: 100
//!   tpm: 100000
//!
//! logging:
//!   enabled: true
//!   level: full
//! "#;
//!
//! let config = ParsedRouteConfig::from_yaml(yaml).unwrap();
//! assert!(config.routing.is_some());
//! assert!(config.quota.is_some());
//! ```

mod strategy;
mod target;
mod config;
mod quota;
mod guardrails;
mod policy;
mod prompt;
mod transform;
mod cache;
mod security;
mod token_limit;

// Strategy types
pub use strategy::RoutingStrategy;

// Target/Routing types
pub use target::{
    RoutingTarget,
    RoutingConfig,
    RetryConfig,
    BackoffStrategy,
    SemanticRoutingConfig,
    SemanticIntent,
    SemanticTarget,
    SmartRoutingConfig,
    SmartOptimizeFor,
    SmartConstraints,
};

// Main config types
pub use config::{
    ParsedRouteConfig,
    LogLevel,
    LoggingConfig,
    RecordConfig,
    RedactConfig,
    SamplingConfig,
    SamplingRule,
};

// Quota types
pub use quota::{
    QuotaConfig,
    BudgetConfig,
    BudgetAction,
    DegradeConfig,
    AlertConfig,
    AlertChannel,
    ConcurrencyConfig,
    QuotaPolicy,
    QuotaLevelConfig,
};

// Guardrails types
pub use guardrails::{
    GuardrailsConfig,
    InputGuardrails,
    OutputGuardrails,
    PiiConfig,
    PiiAction,
    PiiRedactionMode,
    PiiType,
    CustomPiiPattern,
    InjectionConfig,
    InjectionAction,
    SensitiveWordsConfig,
    SensitiveWordsAction,
    SensitiveWordCategory,
    ModerationConfig,
    ModerationProvider,
    OpenAiModerationConfig,
    AzureModerationConfig,
    CustomModerationConfig,
    ModerationAction,
    CustomGuardrail,
    GuardrailResponseConfig,
    CustomGuardrailAction,
    OutputPiiConfig,
    OutputPiiAction,
    ContentFilterConfig,
    ContentCategory,
    ContentFilterAction,
    CustomOutputGuardrail,
    LiabilityConfig,
    LiabilityType,
    LiabilityAction,
    LiabilityRiskLevel,
    CustomLiabilityPattern,
};

// Prompt types
pub use prompt::{
    PromptConfig,
    SystemPromptConfig,
    SystemPromptMode,
    PromptExample,
    PromptRole,
};

// Transform types
pub use transform::{
    TransformConfig,
    RequestTransform,
    ResponseTransform,
    RequestParams,
    ParamConstraints,
    RangeConstraint,
    MessagesConfig,
    TruncateStrategy,
    DisclaimerConfig,
    DisclaimerType,
    DisclaimerPosition,
    DisclaimerCondition,
};

// Cache types
pub use cache::{
    CacheConfig,
    ExactCacheConfig,
    SemanticCacheConfig,
    VectorStore,
    QdrantConfig,
    PineconeConfig,
    CacheExclude,
    CacheExcludeConditions,
};

// Security types
pub use security::{
    SecurityConfig,
    SignatureConfig,
    SignatureAlgorithm,
    SignatureFailureAction,
    IpAllowlistConfig,
    IpAllowlistAction,
};

// Policy types
pub use policy::{
    PolicyConfig,
    PolicyRule,
    PolicyCondition,
    PolicyAction,
};

// Token limit types
pub use token_limit::{
    TokenLimitConfig,
    TokenLimitStrategy,
};
