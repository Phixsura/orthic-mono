//! Authentication audit log storage trait.

use std::net::IpAddr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::error::AuthError;
use crate::types::{AuthAuditEvent, AuthAuditLog};

/// Request to create an audit log entry.
#[derive(Debug, Clone)]
pub struct CreateAuditLog {
    /// Event type.
    pub event_type: AuthAuditEvent,

    /// User ID (may be None for failed login attempts with invalid email).
    pub user_id: Option<String>,

    /// Organization context (if applicable).
    pub organization_id: Option<String>,

    /// Additional event details (JSON).
    pub details: serde_json::Value,

    /// Client IP address.
    pub ip_address: Option<IpAddr>,

    /// User agent string.
    pub user_agent: Option<String>,
}

/// Options for listing audit logs.
#[derive(Debug, Clone, Default)]
pub struct ListAuditLogsOptions {
    /// Filter by event type.
    pub event_type: Option<AuthAuditEvent>,

    /// Filter by user ID.
    pub user_id: Option<String>,

    /// Filter by organization ID.
    pub organization_id: Option<String>,

    /// Filter by IP address.
    pub ip_address: Option<IpAddr>,

    /// Filter by user agent (exact match).
    pub user_agent: Option<String>,

    /// Start time (inclusive).
    pub start_time: Option<DateTime<Utc>>,

    /// End time (exclusive).
    pub end_time: Option<DateTime<Utc>>,

    /// Pagination offset.
    pub offset: u32,

    /// Pagination limit.
    pub limit: u32,
}

/// Store trait for authentication audit logs.
#[async_trait]
pub trait AuthAuditStore: Send + Sync {
    /// Create a new audit log entry.
    async fn create(&self, log: CreateAuditLog) -> Result<AuthAuditLog, AuthError>;

    /// Get an audit log by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<AuthAuditLog>, AuthError>;

    /// List audit logs with filtering and pagination.
    async fn list(&self, options: ListAuditLogsOptions) -> Result<Vec<AuthAuditLog>, AuthError>;

    /// Count audit logs matching the filter.
    async fn count(&self, options: ListAuditLogsOptions) -> Result<u64, AuthError>;

    /// Count recent failed login attempts for a user (for brute force detection).
    async fn count_recent_failed_logins(
        &self,
        user_id: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, AuthError>;

    /// Count recent failed login attempts from an IP address.
    async fn count_recent_failed_logins_by_ip(
        &self,
        ip_address: IpAddr,
        since: DateTime<Utc>,
    ) -> Result<u64, AuthError>;

    /// Delete audit logs older than the specified time (for cleanup).
    async fn delete_older_than(&self, before: DateTime<Utc>) -> Result<u64, AuthError>;
}
