//! Gateway-specific types (not auto-generated).
//!
//! This file is preserved during model regeneration (files starting with _ are kept).

use serde::Serialize;

use super::ApiKey;

/// API Key with secret (returned only on creation).
#[derive(Debug, Clone, Serialize)]
pub struct ApiKeyWithSecret {
    #[serde(flatten)]
    pub key: ApiKey,
    pub secret: String,
}
