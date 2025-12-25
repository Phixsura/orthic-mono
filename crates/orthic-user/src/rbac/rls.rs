//! Row Level Security (RLS) context management.
//!
//! Provides utilities for setting PostgreSQL RLS context variables.

use sqlx::PgPool;

use crate::error::RbacError;

// ============================================================
// RLS Context
// ============================================================

/// RLS context for database operations.
///
/// Sets the current user and organization context for PostgreSQL RLS policies.
#[derive(Debug, Clone)]
pub struct RlsContext {
    user_id: String,
    organization_id: Option<String>,
}

impl RlsContext {
    /// Create a new RLS context for a user.
    pub fn new(user_id: impl Into<String>) -> Self {
        Self {
            user_id: user_id.into(),
            organization_id: None,
        }
    }

    /// Set the organization context.
    pub fn with_organization(mut self, org_id: impl Into<String>) -> Self {
        self.organization_id = Some(org_id.into());
        self
    }

    /// Get the user ID.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    /// Get the organization ID.
    pub fn organization_id(&self) -> Option<&str> {
        self.organization_id.as_deref()
    }

    /// Apply this context to a database connection.
    ///
    /// This sets the PostgreSQL session variables that RLS policies use.
    pub async fn apply(&self, pool: &PgPool) -> Result<(), RbacError> {
        let org_id = self.organization_id.as_deref().unwrap_or("");

        sqlx::query("SELECT set_current_user_context($1, $2)")
            .bind(&self.user_id)
            .bind(org_id)
            .execute(pool)
            .await
            .map_err(|e| RbacError::Database(format!("Failed to set RLS context: {}", e)))?;

        Ok(())
    }

    /// Clear the RLS context.
    pub async fn clear(pool: &PgPool) -> Result<(), RbacError> {
        sqlx::query("SELECT set_current_user_context(NULL, NULL)")
            .execute(pool)
            .await
            .map_err(|e| RbacError::Database(format!("Failed to clear RLS context: {}", e)))?;

        Ok(())
    }
}

// ============================================================
// RLS-Aware Transaction
// ============================================================

/// Execute a closure within an RLS context.
///
/// Sets the RLS context before executing the closure and ensures
/// the context is applied for the duration of the operation.
pub async fn with_rls_context<F, T, E>(
    pool: &PgPool,
    ctx: &RlsContext,
    f: F,
) -> Result<T, E>
where
    F: std::future::Future<Output = Result<T, E>>,
    E: From<RbacError>,
{
    ctx.apply(pool).await?;
    f.await
}

// ============================================================
// RLS Query Helpers
// ============================================================

/// Check if a user has access to an organization using RLS functions.
pub async fn check_org_access(
    pool: &PgPool,
    user_id: &str,
    org_id: &str,
) -> Result<bool, RbacError> {
    // Set context temporarily
    let ctx = RlsContext::new(user_id).with_organization(org_id);
    ctx.apply(pool).await?;

    let result: (bool,) = sqlx::query_as("SELECT has_org_access($1)")
        .bind(org_id)
        .fetch_one(pool)
        .await
        .map_err(|e| RbacError::Database(format!("Failed to check org access: {}", e)))?;

    Ok(result.0)
}

/// Check if the current user is a super admin.
pub async fn check_is_super_admin(pool: &PgPool, user_id: &str) -> Result<bool, RbacError> {
    let ctx = RlsContext::new(user_id);
    ctx.apply(pool).await?;

    let result: (bool,) = sqlx::query_as("SELECT is_super_admin()")
        .fetch_one(pool)
        .await
        .map_err(|e| RbacError::Database(format!("Failed to check super admin: {}", e)))?;

    Ok(result.0)
}

// ============================================================
// RLS Policy Info
// ============================================================

/// Information about RLS policies on a table.
#[derive(Debug, Clone)]
pub struct RlsPolicyInfo {
    /// Table name.
    pub table_name: String,

    /// Whether RLS is enabled on the table.
    pub rls_enabled: bool,

    /// Whether RLS is forced (applies to table owner too).
    pub rls_forced: bool,

    /// List of policy names.
    pub policies: Vec<String>,
}

/// Get RLS policy information for tables.
pub async fn get_rls_info(pool: &PgPool) -> Result<Vec<RlsPolicyInfo>, RbacError> {
    let rows: Vec<(String, bool, bool)> = sqlx::query_as(
        r#"
        SELECT
            relname::text as table_name,
            relrowsecurity as rls_enabled,
            relforcerowsecurity as rls_forced
        FROM pg_class
        WHERE relnamespace = 'public'::regnamespace
          AND relkind = 'r'
          AND relrowsecurity = true
        ORDER BY relname
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| RbacError::Database(format!("Failed to get RLS info: {}", e)))?;

    let mut result = Vec::new();
    for (table_name, rls_enabled, rls_forced) in rows {
        // Get policies for this table
        let policies: Vec<(String,)> = sqlx::query_as(
            r#"
            SELECT polname::text
            FROM pg_policy
            WHERE polrelid = $1::regclass
            ORDER BY polname
            "#,
        )
        .bind(&table_name)
        .fetch_all(pool)
        .await
        .map_err(|e| RbacError::Database(format!("Failed to get policies: {}", e)))?;

        result.push(RlsPolicyInfo {
            table_name,
            rls_enabled,
            rls_forced,
            policies: policies.into_iter().map(|(p,)| p).collect(),
        });
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rls_context_creation() {
        let ctx = RlsContext::new("usr_123");
        assert_eq!(ctx.user_id(), "usr_123");
        assert!(ctx.organization_id().is_none());
    }

    #[test]
    fn test_rls_context_with_org() {
        let ctx = RlsContext::new("usr_123").with_organization("org_456");
        assert_eq!(ctx.user_id(), "usr_123");
        assert_eq!(ctx.organization_id(), Some("org_456"));
    }
}
