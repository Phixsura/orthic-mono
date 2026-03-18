//! HTTP API handlers for orthic-console.
//!
//! This module contains all REST API handlers organized by resource:
//! - `health` - Health and readiness checks
//! - `api_key` - API Key management
//! - `route` - Route management
//! - `provider` - Provider management
//! - `billing` - Billing management
//! - `webhook` - Webhook management
//! - `chat_log` - Chat logs
//! - `feedback` - User feedback (Helicone-style)
//! - `pii_rule` - PII rules
//! - `metrics` - Metrics queries (VictoriaMetrics proxy)
//! - `dashboard` - Custom dashboards and projects
//! - `alerts` - Alert rules and budget management
//! - `user_mgmt` - User management (proxy to orthic-user)

pub mod alerts;
pub mod api_key;
pub mod audit_log;
pub mod billing;
pub mod budget;
pub mod chat_log;
pub mod dashboard;
pub mod feedback;
pub mod health;
pub mod metrics;
pub mod model_catalog;
#[cfg(feature = "openapi")]
pub mod openapi;
pub mod pii_rule;
pub mod playground;
pub mod prompt_template;
pub mod provider;
pub mod provider_key;
pub mod route;
pub mod session;
pub mod standalone_auth;
pub mod user_mgmt;
pub mod webhook;

pub use alerts::alerts_routes;
pub use api_key::api_key_routes;
pub use audit_log::audit_log_routes;
pub use billing::billing_routes;
pub use budget::budget_routes;
pub use chat_log::chat_log_routes;
pub use dashboard::dashboard_routes;
pub use feedback::feedback_routes;
pub use health::{health_routes, DependencyStatus, HealthResponse, ReadyResponse};
pub use metrics::metrics_routes;
pub use model_catalog::model_catalog_routes;
#[cfg(feature = "openapi")]
pub use openapi::openapi_routes;
pub use pii_rule::pii_rule_routes;
pub use playground::playground_routes;
pub use prompt_template::prompt_template_routes;
pub use provider::provider_routes;
pub use provider_key::provider_key_routes;
pub use route::route_routes;
pub use session::session_routes;
pub use standalone_auth::standalone_auth_routes;
pub use user_mgmt::user_mgmt_routes;
pub use webhook::webhook_routes;
