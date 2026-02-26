//! Audit log service for orthic-console.
//!
//! Provides business logic for querying admin audit logs including:
//! - List with filtering and pagination
//! - Get single audit log entry
//! - Organization-scoped access control

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use orthic_storage::{AuditLog, AuditLogQuery, AuditStore, Store};
use orthic_telemetry::debug_;
use serde::Deserialize;

/// Audit log service.
#[derive(Clone)]
pub struct AuditLogService {
    store: AuditStore,
}

/// Query parameters for listing audit logs.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListAuditLogsQuery {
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

/// Audit log info for service layer.
#[derive(Debug, Clone)]
pub struct AuditLogInfo {
    pub id: i64,
    pub actor_id: String,
    pub actor_type: String,
    pub actor_ip: Option<String>,
    pub organization_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub details: Option<serde_json::Value>,
    pub logid: Option<String>,
    pub user_agent: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Paginated audit logs result.
#[derive(Debug, Clone)]
pub struct PaginatedAuditLogs {
    pub items: Vec<AuditLogInfo>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

impl AuditLogService {
    pub fn new(store: Store) -> Self {
        let pool = store.pool().clone();
        Self {
            store: AuditStore::new(pool),
        }
    }

    /// List audit logs with optional filtering and pagination.
    pub async fn list_audit_logs(
        &self,
        organization_id: &str,
        query: ListAuditLogsQuery,
    ) -> ConsoleResult<PaginatedAuditLogs> {
        debug_!(organization_id = %organization_id, "Listing audit logs");

        let limit = query.limit.unwrap_or(20).clamp(1, 100);
        let offset = query.offset.unwrap_or(0).max(0);

        let storage_query = AuditLogQuery {
            actor_id: query.actor_id,
            actor_type: None,
            organization_id: Some(organization_id.to_string()),
            action: query.action,
            resource_type: query.resource_type,
            resource_id: query.resource_id,
            status: query.status,
            start_time: query.start_time,
            end_time: query.end_time,
            limit: Some(limit),
            offset: Some(offset),
        };

        // Count with same org scope
        let count_query = AuditLogQuery {
            organization_id: Some(organization_id.to_string()),
            ..Default::default()
        };
        let total = self.store.count(count_query).await?;

        let logs = self.store.list(storage_query).await?;
        let items: Vec<AuditLogInfo> = logs.into_iter().map(AuditLogInfo::from).collect();

        debug_!(organization_id = %organization_id, count = items.len(), total = total, "Audit logs listed");
        Ok(PaginatedAuditLogs {
            items,
            total,
            limit,
            offset,
        })
    }

    /// Get a single audit log entry by ID.
    pub async fn get_audit_log(
        &self,
        organization_id: &str,
        id: i64,
    ) -> ConsoleResult<AuditLogInfo> {
        debug_!(organization_id = %organization_id, id = id, "Getting audit log");

        let log = self.store.get(id).await.map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ConsoleError::not_found(&format!("audit_log: {}", id))
            }
            _ => ConsoleError::internal(e.to_string()),
        })?;

        // Verify org ownership
        if log.organization_id.as_deref() != Some(organization_id) {
            return Err(ConsoleError::not_found(&format!("audit_log: {}", id)));
        }

        Ok(AuditLogInfo::from(log))
    }
}

impl From<AuditLog> for AuditLogInfo {
    fn from(log: AuditLog) -> Self {
        Self {
            id: log.id,
            actor_id: log.actor_id,
            actor_type: log.actor_type,
            actor_ip: log.actor_ip,
            organization_id: log.organization_id,
            action: log.action,
            resource_type: log.resource_type,
            resource_id: log.resource_id,
            details: log.details,
            logid: log.logid,
            user_agent: log.user_agent,
            status: log.status,
            error_message: log.error_message,
            created_at: log.created_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_audit_logs_query_defaults() {
        let query = ListAuditLogsQuery::default();
        assert!(query.actor_id.is_none());
        assert!(query.action.is_none());
        assert!(query.limit.is_none());
        assert!(query.offset.is_none());
    }

    #[test]
    fn test_paginated_audit_logs_struct() {
        let paginated = PaginatedAuditLogs {
            items: vec![],
            total: 0,
            limit: 20,
            offset: 0,
        };
        assert_eq!(paginated.items.len(), 0);
        assert_eq!(paginated.total, 0);
    }
}
