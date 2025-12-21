//! Audit event types.

use serde::Serialize;
use std::time::SystemTime;

/// Event type.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    Request,
    Response,
    AuthSuccess,
    AuthFailure,
    RateLimited,
    QuotaExceeded,
    ContentBlocked,
    Error,
}

/// Audit event.
#[derive(Debug, Clone, Serialize)]
pub struct AuditEvent {
    pub timestamp: SystemTime,
    pub event_type: EventType,
    pub request_id: String,
    pub tenant_id: Option<String>,
    pub user_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub latency_ms: Option<u64>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub status_code: Option<u16>,
    pub error: Option<String>,
}

impl AuditEvent {
    pub fn new(event_type: EventType, request_id: String) -> Self {
        Self {
            timestamp: SystemTime::now(),
            event_type,
            request_id,
            tenant_id: None,
            user_id: None,
            model: None,
            provider: None,
            latency_ms: None,
            tokens_in: None,
            tokens_out: None,
            status_code: None,
            error: None,
        }
    }
}
