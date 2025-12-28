//! PostgreSQL implementation of AuthAuditStore.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use std::net::IpAddr;

use super::helpers::row_to_auth_audit_log;
use crate::error::AuthError;
use crate::store::{AuthAuditStore, CreateAuditLog, ListAuditLogsOptions};
use crate::types::{id_prefix, AuthAuditLog};

/// PostgreSQL implementation of AuthAuditStore.
#[derive(Clone)]
pub struct PgAuthAuditStore {
    pool: PgPool,
}

impl PgAuthAuditStore {
    /// Create a new PostgreSQL audit store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AuthAuditStore for PgAuthAuditStore {
    async fn create(&self, log: CreateAuditLog) -> Result<AuthAuditLog, AuthError> {
        let id = format!("{}{}", id_prefix::AUTH_AUDIT_LOG, uuid::Uuid::new_v4());
        let event_type_str = log.event_type.as_str();
        let ip_str = log.ip_address.map(|ip| ip.to_string());

        let row = sqlx::query(
            r#"
            INSERT INTO auth_audit_logs (id, event_type, user_id, organization_id, details, ip_address, user_agent)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, event_type, user_id, organization_id, details, ip_address, user_agent, created_at
            "#,
        )
        .bind(&id)
        .bind(event_type_str)
        .bind(&log.user_id)
        .bind(&log.organization_id)
        .bind(&log.details)
        .bind(&ip_str)
        .bind(&log.user_agent)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create audit log: {}", e)))?;

        Ok(row_to_auth_audit_log(&row))
    }

    async fn get_by_id(&self, id: &str) -> Result<Option<AuthAuditLog>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, event_type, user_id, organization_id, details, ip_address, user_agent, created_at
            FROM auth_audit_logs
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to get audit log: {}", e)))?;

        Ok(row.map(|r| row_to_auth_audit_log(&r)))
    }

    async fn list(&self, options: ListAuditLogsOptions) -> Result<Vec<AuthAuditLog>, AuthError> {
        let mut query = String::from(
            r#"
            SELECT id, event_type, user_id, organization_id, details, ip_address, user_agent, created_at
            FROM auth_audit_logs
            WHERE 1=1
            "#,
        );

        let mut param_idx = 1;
        let mut bindings: Vec<String> = Vec::new();

        if let Some(ref event_type) = options.event_type {
            query.push_str(&format!(" AND event_type = ${}", param_idx));
            bindings.push(event_type.as_str().to_string());
            param_idx += 1;
        }

        if let Some(ref user_id) = options.user_id {
            query.push_str(&format!(" AND user_id = ${}", param_idx));
            bindings.push(user_id.clone());
            param_idx += 1;
        }

        if let Some(ref org_id) = options.organization_id {
            query.push_str(&format!(" AND organization_id = ${}", param_idx));
            bindings.push(org_id.clone());
            param_idx += 1;
        }

        if let Some(ref ip) = options.ip_address {
            query.push_str(&format!(" AND ip_address = ${}", param_idx));
            bindings.push(ip.to_string());
            param_idx += 1;
        }

        if let Some(ref ua) = options.user_agent {
            query.push_str(&format!(" AND user_agent = ${}", param_idx));
            bindings.push(ua.clone());
            param_idx += 1;
        }

        if let Some(ref start) = options.start_time {
            query.push_str(&format!(" AND created_at >= ${}", param_idx));
            bindings.push(start.to_rfc3339());
            param_idx += 1;
        }

        if let Some(ref end) = options.end_time {
            query.push_str(&format!(" AND created_at < ${}", param_idx));
            bindings.push(end.to_rfc3339());
            param_idx += 1;
        }

        query.push_str(" ORDER BY created_at DESC");
        query.push_str(&format!(" LIMIT ${}", param_idx));
        param_idx += 1;
        query.push_str(&format!(" OFFSET ${}", param_idx));

        let mut sql_query = sqlx::query(&query);
        for binding in &bindings {
            sql_query = sql_query.bind(binding);
        }
        let sanitized_limit = crate::store::sanitize_limit(options.limit);
        let sanitized_offset = crate::store::sanitize_offset(options.offset);
        sql_query = sql_query
            .bind(sanitized_limit as i64)
            .bind(sanitized_offset as i64);

        let rows = sql_query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to list audit logs: {}", e)))?;

        Ok(rows.iter().map(row_to_auth_audit_log).collect())
    }

    async fn count(&self, options: ListAuditLogsOptions) -> Result<u64, AuthError> {
        let mut query = String::from("SELECT COUNT(*) as count FROM auth_audit_logs WHERE 1=1");
        let mut bindings: Vec<String> = Vec::new();
        let mut param_idx = 1;

        if let Some(ref event_type) = options.event_type {
            query.push_str(&format!(" AND event_type = ${}", param_idx));
            bindings.push(event_type.as_str().to_string());
            param_idx += 1;
        }

        if let Some(ref user_id) = options.user_id {
            query.push_str(&format!(" AND user_id = ${}", param_idx));
            bindings.push(user_id.clone());
            param_idx += 1;
        }

        if let Some(ref org_id) = options.organization_id {
            query.push_str(&format!(" AND organization_id = ${}", param_idx));
            bindings.push(org_id.clone());
            param_idx += 1;
        }

        if let Some(ref ip) = options.ip_address {
            query.push_str(&format!(" AND ip_address = ${}", param_idx));
            bindings.push(ip.to_string());
            param_idx += 1;
        }

        if let Some(ref ua) = options.user_agent {
            query.push_str(&format!(" AND user_agent = ${}", param_idx));
            bindings.push(ua.clone());
            param_idx += 1;
        }

        if let Some(ref start) = options.start_time {
            query.push_str(&format!(" AND created_at >= ${}", param_idx));
            bindings.push(start.to_rfc3339());
            param_idx += 1;
        }

        if let Some(ref end) = options.end_time {
            query.push_str(&format!(" AND created_at < ${}", param_idx));
            bindings.push(end.to_rfc3339());
        }

        let _ = param_idx;

        let mut sql_query = sqlx::query(&query);
        for binding in &bindings {
            sql_query = sql_query.bind(binding);
        }

        let row = sql_query
            .fetch_one(&self.pool)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to count audit logs: {}", e)))?;

        let count: i64 = row.get("count");
        Ok(count as u64)
    }

    async fn count_recent_failed_logins(
        &self,
        user_id: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT COUNT(*) as count
            FROM auth_audit_logs
            WHERE user_id = $1
              AND event_type = 'login_failed'
              AND created_at >= $2
            "#,
        )
        .bind(user_id)
        .bind(since)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to count failed logins: {}", e)))?;

        let count: i64 = row.get("count");
        Ok(count as u64)
    }

    async fn count_recent_failed_logins_by_ip(
        &self,
        ip_address: IpAddr,
        since: DateTime<Utc>,
    ) -> Result<u64, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT COUNT(*) as count
            FROM auth_audit_logs
            WHERE ip_address = $1
              AND event_type = 'login_failed'
              AND created_at >= $2
            "#,
        )
        .bind(ip_address.to_string())
        .bind(since)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to count failed logins by IP: {}", e)))?;

        let count: i64 = row.get("count");
        Ok(count as u64)
    }

    async fn delete_older_than(&self, before: DateTime<Utc>) -> Result<u64, AuthError> {
        let result = sqlx::query("DELETE FROM auth_audit_logs WHERE created_at < $1")
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to delete old audit logs: {}", e)))?;

        Ok(result.rows_affected())
    }
}
