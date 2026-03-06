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

mod cache;
mod config;
mod guardrails;
mod policy;
mod prompt;
mod quota;
mod security;
mod strategy;
mod target;
mod token_limit;
mod tools;
mod transform;

// Strategy types
pub use strategy::RoutingStrategy;

// Target/Routing types
pub use target::{
    BackoffStrategy, RetryConfig, RoutingConfig, RoutingTarget, SemanticIntent,
    SemanticRoutingConfig, SemanticTarget, SmartConstraints, SmartOptimizeFor, SmartRoutingConfig,
};

// Main config types
pub use config::{
    LogLevel, LoggingConfig, ParsedRouteConfig, RecordConfig, RedactConfig, SamplingConfig,
    SamplingRule,
};

// Quota types
pub use quota::{
    AlertChannel, AlertConfig, BudgetAction, BudgetConfig, ConcurrencyConfig, DegradeConfig,
    QuotaConfig, QuotaLevelConfig, QuotaPolicy,
};

// Guardrails types
pub use guardrails::{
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
pub use prompt::{PromptConfig, PromptExample, PromptRole, SystemPromptConfig, SystemPromptMode};

// Transform types
pub use transform::{
    DisclaimerCondition, DisclaimerConfig, DisclaimerPosition, DisclaimerType, MessagesConfig,
    ParamConstraints, RangeConstraint, RequestParams, RequestTransform, ResponseTransform,
    TransformConfig, TruncateStrategy,
};

// Cache types
pub use cache::{
    CacheConfig, CacheExclude, CacheExcludeConditions, ExactCacheConfig, PineconeConfig,
    QdrantConfig, SemanticCacheConfig, VectorStore,
};

// Security types
pub use security::{
    IpAllowlistAction, IpAllowlistConfig, SecurityConfig, SignatureAlgorithm, SignatureConfig,
    SignatureFailureAction,
};

// Policy types
pub use policy::{PolicyAction, PolicyCondition, PolicyConfig, PolicyRule};

// Token limit types
pub use token_limit::{TokenLimitConfig, TokenLimitStrategy};

// Tool execution types
pub use tools::{BuiltinToolConfig, ToolConfig, ToolEndpoint, ToolPermissions, WebSearchConfig};
