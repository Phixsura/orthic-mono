//! Proxy request wrapper.

use bytes::Bytes;
use http::HeaderMap;
use std::collections::HashMap;

/// Proxy request with metadata.
#[derive(Debug)]
pub struct ProxyRequest {
    pub method: http::Method,
    pub uri: http::Uri,
    pub headers: HeaderMap,
    pub body: Bytes,
    pub metadata: HashMap<String, String>,
}

impl ProxyRequest {
    pub fn new(method: http::Method, uri: http::Uri, headers: HeaderMap, body: Bytes) -> Self {
        Self {
            method,
            uri,
            headers,
            body,
            metadata: HashMap::new(),
        }
    }

    pub fn set_metadata(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.metadata.insert(key.into(), value.into());
    }

    pub fn get_metadata(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).map(|s| s.as_str())
    }
}
