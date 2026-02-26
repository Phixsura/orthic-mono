//! Audit log DTOs for API layer.

use crate::service::AuditLogInfo;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Query parameters for listing audit logs.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListAuditLogsParams {
    pub actor_id: Option<String>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<String>,
    pub status: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Audit log response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct AuditLogResponse {
    pub id: i64,
    pub actor_id: String,
    pub actor_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_ip: Option<String>,
    pub action: String,
    pub resource_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Pagination info.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct AuditLogPaginationResponse {
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

/// Paginated audit logs response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ListAuditLogsResponse {
    pub data: Vec<AuditLogResponse>,
    pub pagination: AuditLogPaginationResponse,
}

impl From<AuditLogInfo> for AuditLogResponse {
    fn from(info: AuditLogInfo) -> Self {
        Self {
            id: info.id,
            actor_id: info.actor_id,
            actor_type: info.actor_type,
            actor_ip: info.actor_ip,
            action: info.action,
            resource_type: info.resource_type,
            resource_id: info.resource_id,
            details: info.details,
            user_agent: info.user_agent,
            status: info.status,
            error_message: info.error_message,
            created_at: info.created_at,
        }
    }
}
