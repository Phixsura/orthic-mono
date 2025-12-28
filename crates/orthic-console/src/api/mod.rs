//! HTTP API handlers for orthic-console.
//!
//! This module contains all REST API handlers organized by resource:
//! - `health` - Health and readiness checks
//! - `api_key` - API Key management (M2)
//! - `endpoint` - Endpoint management (M3)
//! - `provider` - Provider management (M4)
//! - `usage` - Usage statistics (M5)
//! - `billing` - Billing management (M6)
//! - `webhook` - Webhook management (M7)
//! - `chat_log` - Chat logs (M8 migration)
//! - `pii_rule` - PII rules (M8 migration)
//! - `settings` - Settings management (M8 migration)

pub mod api_key;
pub mod billing;
pub mod chat_log;
pub mod endpoint;
pub mod health;
pub mod pii_rule;
pub mod provider;
pub mod settings;
pub mod usage;
pub mod webhook;

pub use api_key::api_key_routes;
pub use billing::billing_routes;
pub use chat_log::chat_log_routes;
pub use endpoint::endpoint_routes;
pub use health::{health_routes, HealthResponse, ReadyResponse};
pub use pii_rule::pii_rule_routes;
pub use provider::provider_routes;
pub use settings::settings_routes;
pub use usage::usage_routes;
pub use webhook::webhook_routes;
