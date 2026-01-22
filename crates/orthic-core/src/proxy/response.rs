//! Proxy response wrapper.

use bytes::Bytes;
use http::{HeaderMap, StatusCode};

/// Proxy response.
#[derive(Debug)]
pub struct ProxyResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl ProxyResponse {
    pub fn new(status: StatusCode, body: Bytes) -> Self {
        Self {
            status,
            headers: HeaderMap::new(),
            body,
        }
    }

    pub fn ok(body: Bytes) -> Self {
        Self::new(StatusCode::OK, body)
    }

    pub fn error(status: StatusCode, msg: &str) -> Self {
        let body = format!(r#"{{"error":"{}"}}"#, msg);
        Self::new(status, Bytes::from(body))
    }
}
