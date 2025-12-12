//! API key authentication.

use std::collections::HashMap;

/// API key metadata.
#[derive(Debug, Clone)]
pub struct ApiKeyInfo {
    pub key_id: String,
    pub tenant_id: String,
    pub user_id: Option<String>,
    pub roles: Vec<String>,
}

/// API key authenticator.
pub struct ApiKeyAuth {
    keys: HashMap<String, ApiKeyInfo>,
}

impl ApiKeyAuth {
    pub fn new() -> Self {
        Self {
            keys: HashMap::new(),
        }
    }

    pub fn register(&mut self, key: String, info: ApiKeyInfo) {
        self.keys.insert(key, info);
    }

    pub fn validate(&self, key: &str) -> Option<&ApiKeyInfo> {
        self.keys.get(key)
    }
}

impl Default for ApiKeyAuth {
    fn default() -> Self {
        Self::new()
    }
}
