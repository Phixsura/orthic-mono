//! Audit log storage operations.

use crate::models::{AuditLog, AuditLogChangeset};
use crate::{DbPool, StorageError};
use chrono::{DateTime, Utc};

/// Storage operations for audit logs.
#[derive(Clone)]
pub struct AuditStore {
    pool: DbPool,
}

/// Query parameters for listing audit logs.
#[derive(Debug, Clone, Default)]
pub struct AuditLogQuery {
    pub actor_id: Option<String>,
    pub actor_type: Option<String>,
    pub organization_id: Option<String>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<String>,
    pub status: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl AuditStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Record an audit log entry.
    pub async fn log(&self, entry: AuditLogChangeset) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO audit_logs
                (actor_id, actor_type, actor_ip, organization_id,
                 action, resource_type, resource_id, details,
                 request_id, user_agent, status, error_message)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id
            "#,
        )
        .bind(&entry.actor_id)
        .bind(&entry.actor_type)
        .bind(&entry.actor_ip)
        .bind(&entry.organization_id)
        .bind(&entry.action)
        .bind(&entry.resource_type)
        .bind(&entry.resource_id)
        .bind(&entry.details)
        .bind(&entry.request_id)
        .bind(&entry.user_agent)
        .bind(&entry.status)
        .bind(&entry.error_message)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// List audit logs with optional filters.
    pub async fn list(&self, query: AuditLogQuery) -> Result<Vec<AuditLog>, StorageError> {
        let limit = query.limit.unwrap_or(100).min(1000);
        let offset = query.offset.unwrap_or(0);

        // Build dynamic query with filters
        let mut sql = String::from(
            r#"
            SELECT id, actor_id, actor_type, actor_ip, organization_id,
                   action, resource_type, resource_id, details,
                   request_id, user_agent, status, error_message, created_at
            FROM audit_logs
            WHERE 1=1
            "#,
        );

        let mut params: Vec<String> = Vec::new();
        let mut param_idx = 1;

        if let Some(ref actor_id) = query.actor_id {
            sql.push_str(&format!(" AND actor_id = ${}", param_idx));
            params.push(actor_id.clone());
            param_idx += 1;
        }

        if let Some(ref actor_type) = query.actor_type {
            sql.push_str(&format!(" AND actor_type = ${}", param_idx));
            params.push(actor_type.clone());
            param_idx += 1;
        }

        if let Some(ref org_id) = query.organization_id {
            sql.push_str(&format!(" AND organization_id = ${}", param_idx));
            params.push(org_id.clone());
            param_idx += 1;
        }

        if let Some(ref action) = query.action {
            sql.push_str(&format!(" AND action = ${}", param_idx));
            params.push(action.clone());
            param_idx += 1;
        }

        if let Some(ref resource_type) = query.resource_type {
            sql.push_str(&format!(" AND resource_type = ${}", param_idx));
            params.push(resource_type.clone());
            param_idx += 1;
        }

        if let Some(ref resource_id) = query.resource_id {
            sql.push_str(&format!(" AND resource_id = ${}", param_idx));
            params.push(resource_id.clone());
            param_idx += 1;
        }

        if let Some(ref status) = query.status {
            sql.push_str(&format!(" AND status = ${}", param_idx));
            params.push(status.clone());
            param_idx += 1;
        }

        // Handle time range separately since they're DateTime types
        if query.start_time.is_some() {
            sql.push_str(&format!(" AND created_at >= ${}", param_idx));
            param_idx += 1;
        }

        if query.end_time.is_some() {
            sql.push_str(&format!(" AND created_at <= ${}", param_idx));
            // param_idx += 1;  // Not needed after last usage
        }

        sql.push_str(" ORDER BY created_at DESC");
        sql.push_str(&format!(" LIMIT {} OFFSET {}", limit, offset));

        // Build and execute the query
        let mut sqlx_query = sqlx::query_as::<_, AuditLog>(&sql);

        // Bind string parameters
        for param in &params {
            sqlx_query = sqlx_query.bind(param);
        }

        // Bind time parameters
        if let Some(start) = query.start_time {
            sqlx_query = sqlx_query.bind(start);
        }
        if let Some(end) = query.end_time {
            sqlx_query = sqlx_query.bind(end);
        }

        sqlx_query.fetch_all(&self.pool).await.map_err(Into::into)
    }

    /// Get a single audit log entry by ID.
    pub async fn get(&self, id: i64) -> Result<AuditLog, StorageError> {
        sqlx::query_as::<_, AuditLog>(
            r#"
            SELECT id, actor_id, actor_type, actor_ip, organization_id,
                   action, resource_type, resource_id, details,
                   request_id, user_agent, status, error_message, created_at
            FROM audit_logs
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("audit_log: {id}")))
    }

    /// Count audit logs matching the query.
    pub async fn count(&self, query: AuditLogQuery) -> Result<i64, StorageError> {
        // Simplified count - just count with optional org filter
        let row: (i64,) = if let Some(ref org_id) = query.organization_id {
            sqlx::query_as("SELECT COUNT(*) FROM audit_logs WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&self.pool)
                .await?
        } else if let Some(ref actor_id) = query.actor_id {
            sqlx::query_as("SELECT COUNT(*) FROM audit_logs WHERE actor_id = $1")
                .bind(actor_id)
                .fetch_one(&self.pool)
                .await?
        } else {
            sqlx::query_as("SELECT COUNT(*) FROM audit_logs")
                .fetch_one(&self.pool)
                .await?
        };
        Ok(row.0)
    }

    /// Delete old audit logs (for retention policy).
    pub async fn delete_before(&self, before: DateTime<Utc>) -> Result<u64, StorageError> {
        let result = sqlx::query("DELETE FROM audit_logs WHERE created_at < $1")
            .bind(before)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }

    /// Get audit logs for a specific resource.
    pub async fn list_by_resource(
        &self,
        resource_type: &str,
        resource_id: &str,
        limit: Option<i64>,
    ) -> Result<Vec<AuditLog>, StorageError> {
        let limit = limit.unwrap_or(100).min(1000);
        sqlx::query_as::<_, AuditLog>(
            r#"
            SELECT id, actor_id, actor_type, actor_ip, organization_id,
                   action, resource_type, resource_id, details,
                   request_id, user_agent, status, error_message, created_at
            FROM audit_logs
            WHERE resource_type = $1 AND resource_id = $2
            ORDER BY created_at DESC
            LIMIT $3
            "#,
        )
        .bind(resource_type)
        .bind(resource_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get recent audit logs for an actor.
    pub async fn list_by_actor(
        &self,
        actor_id: &str,
        limit: Option<i64>,
    ) -> Result<Vec<AuditLog>, StorageError> {
        let limit = limit.unwrap_or(100).min(1000);
        sqlx::query_as::<_, AuditLog>(
            r#"
            SELECT id, actor_id, actor_type, actor_ip, organization_id,
                   action, resource_type, resource_id, details,
                   request_id, user_agent, status, error_message, created_at
            FROM audit_logs
            WHERE actor_id = $1
            ORDER BY created_at DESC
            LIMIT $2
            "#,
        )
        .bind(actor_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }
}

/// Helper to create audit log entries for common actions.
pub struct AuditAction;

impl AuditAction {
    // Provider actions
    pub const PROVIDER_CREATE: &'static str = "provider.create";
    pub const PROVIDER_UPDATE: &'static str = "provider.update";
    pub const PROVIDER_DELETE: &'static str = "provider.delete";

    // Endpoint actions
    pub const ENDPOINT_CREATE: &'static str = "endpoint.create";
    pub const ENDPOINT_UPDATE: &'static str = "endpoint.update";
    pub const ENDPOINT_DELETE: &'static str = "endpoint.delete";

    // API Key actions
    pub const API_KEY_CREATE: &'static str = "api_key.create";
    pub const API_KEY_UPDATE: &'static str = "api_key.update";
    pub const API_KEY_DELETE: &'static str = "api_key.delete";
    pub const API_KEY_REVOKE: &'static str = "api_key.revoke";

    // Organization actions
    pub const ORG_CREATE: &'static str = "organization.create";
    pub const ORG_UPDATE: &'static str = "organization.update";
    pub const ORG_DELETE: &'static str = "organization.delete";
    pub const ORG_MEMBER_ADD: &'static str = "organization.member.add";
    pub const ORG_MEMBER_REMOVE: &'static str = "organization.member.remove";
    pub const ORG_MEMBER_ROLE_UPDATE: &'static str = "organization.member.role_update";

    // Team actions
    pub const TEAM_CREATE: &'static str = "team.create";
    pub const TEAM_UPDATE: &'static str = "team.update";
    pub const TEAM_DELETE: &'static str = "team.delete";
    pub const TEAM_MEMBER_ADD: &'static str = "team.member.add";
    pub const TEAM_MEMBER_REMOVE: &'static str = "team.member.remove";

    // Webhook actions
    pub const WEBHOOK_CREATE: &'static str = "webhook.create";
    pub const WEBHOOK_UPDATE: &'static str = "webhook.update";
    pub const WEBHOOK_DELETE: &'static str = "webhook.delete";
    pub const WEBHOOK_TEST: &'static str = "webhook.test";

    // Auth actions
    pub const AUTH_LOGIN: &'static str = "auth.login";
    pub const AUTH_LOGOUT: &'static str = "auth.logout";
    pub const AUTH_TOKEN_REFRESH: &'static str = "auth.token_refresh";

    // System actions
    pub const SYSTEM_CONFIG_UPDATE: &'static str = "system.config.update";
}

/// Resource types for audit logs.
pub struct AuditResourceType;

impl AuditResourceType {
    pub const PROVIDER: &'static str = "provider";
    pub const ENDPOINT: &'static str = "endpoint";
    pub const API_KEY: &'static str = "api_key";
    pub const ORGANIZATION: &'static str = "organization";
    pub const TEAM: &'static str = "team";
    pub const WEBHOOK: &'static str = "webhook";
    pub const USER: &'static str = "user";
    pub const SYSTEM: &'static str = "system";
}

/// Actor types for audit logs.
pub struct AuditActorType;

impl AuditActorType {
    pub const USER: &'static str = "user";
    pub const API_KEY: &'static str = "api_key";
    pub const SYSTEM: &'static str = "system";
}

/// Status values for audit logs.
pub struct AuditStatus;

impl AuditStatus {
    pub const SUCCESS: &'static str = "success";
    pub const FAILURE: &'static str = "failure";
}
