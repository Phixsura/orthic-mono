//! PostgreSQL implementation of RoleStore.

use async_trait::async_trait;
use sqlx::{PgPool, Row};

use super::helpers::is_unique_violation;
use crate::error::RbacError;
use crate::rbac::{CreateRoleInput, RoleStore, UpdateRoleInput};
use crate::types::{Permission, Role, RoleAssignment};

/// PostgreSQL implementation of RoleStore.
#[derive(Clone)]
pub struct PgRoleStore {
    pool: PgPool,
}

impl PgRoleStore {
    /// Create a new PostgreSQL role store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_role(row: &sqlx::postgres::PgRow) -> Role {
    Role {
        id: row.get("id"),
        organization_id: row.get("organization_id"),
        name: row.get("name"),
        display_name: row.get("display_name"),
        description: row.get("description"),
        role_type: row.get("role_type"),
        is_enabled: row.get("is_enabled"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn row_to_permission(row: &sqlx::postgres::PgRow) -> Permission {
    Permission {
        id: row.get("id"),
        resource_type: row.get("resource_type"),
        action: row.get("action"),
        name: row.get("name"),
        display_name: row.get("display_name"),
        category: row.get("category"),
        created_at: row.get("created_at"),
    }
}

fn row_to_role_assignment(row: &sqlx::postgres::PgRow) -> RoleAssignment {
    RoleAssignment {
        id: row.get("id"),
        user_id: row.get("user_id"),
        role_id: row.get("role_id"),
        scope_type: row.get("scope_type"),
        scope_id: row.get("scope_id"),
        assigned_by: row.get("assigned_by"),
        valid_from: row.get("valid_from"),
        valid_until: row.get("valid_until"),
        is_active: row.get("is_active"),
        created_at: row.get("created_at"),
    }
}

#[async_trait]
impl RoleStore for PgRoleStore {
    async fn get_role_by_id(&self, id: &str) -> Result<Option<Role>, RbacError> {
        let row = sqlx::query(
            r#"
            SELECT id, organization_id, name, display_name, description,
                   role_type, is_enabled, created_at, updated_at
            FROM roles
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(row.map(|r| row_to_role(&r)))
    }

    async fn get_role_by_name(
        &self,
        org_id: Option<&str>,
        name: &str,
    ) -> Result<Option<Role>, RbacError> {
        let row = match org_id {
            Some(oid) => {
                sqlx::query(
                    r#"
                    SELECT id, organization_id, name, display_name, description,
                           role_type, is_enabled, created_at, updated_at
                    FROM roles
                    WHERE (organization_id = $1 OR organization_id IS NULL)
                          AND name = $2
                    ORDER BY organization_id NULLS LAST
                    LIMIT 1
                    "#,
                )
                .bind(oid)
                .bind(name)
                .fetch_optional(&self.pool)
                .await
            }
            None => {
                sqlx::query(
                    r#"
                    SELECT id, organization_id, name, display_name, description,
                           role_type, is_enabled, created_at, updated_at
                    FROM roles
                    WHERE organization_id IS NULL AND name = $1
                    "#,
                )
                .bind(name)
                .fetch_optional(&self.pool)
                .await
            }
        }
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(row.map(|r| row_to_role(&r)))
    }

    async fn list_roles(&self, org_id: Option<&str>) -> Result<Vec<Role>, RbacError> {
        let rows = match org_id {
            Some(oid) => {
                sqlx::query(
                    r#"
                    SELECT id, organization_id, name, display_name, description,
                           role_type, is_enabled, created_at, updated_at
                    FROM roles
                    WHERE organization_id = $1 OR organization_id IS NULL
                    ORDER BY role_type, name
                    "#,
                )
                .bind(oid)
                .fetch_all(&self.pool)
                .await
            }
            None => {
                sqlx::query(
                    r#"
                    SELECT id, organization_id, name, display_name, description,
                           role_type, is_enabled, created_at, updated_at
                    FROM roles
                    WHERE organization_id IS NULL
                    ORDER BY role_type, name
                    "#,
                )
                .fetch_all(&self.pool)
                .await
            }
        }
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_role).collect())
    }

    async fn get_role_permissions(&self, role_id: &str) -> Result<Vec<Permission>, RbacError> {
        let rows = sqlx::query(
            r#"
            SELECT p.id, p.resource_type, p.action, p.name, p.display_name,
                   p.category, p.created_at
            FROM permissions p
            INNER JOIN role_permissions rp ON rp.permission_id = p.id
            WHERE rp.role_id = $1
            ORDER BY p.category, p.name
            "#,
        )
        .bind(role_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_permission).collect())
    }

    async fn get_user_roles(
        &self,
        user_id: &str,
        org_id: Option<&str>,
    ) -> Result<Vec<RoleAssignment>, RbacError> {
        let rows = match org_id {
            Some(oid) => {
                sqlx::query(
                    r#"
                    SELECT ra.id, ra.user_id, ra.role_id, ra.scope_type, ra.scope_id,
                           ra.assigned_by, ra.valid_from, ra.valid_until, ra.is_active,
                           ra.created_at
                    FROM role_assignments ra
                    WHERE ra.user_id = $1
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                          AND (ra.scope_id = $2 OR ra.scope_type = 'system')
                    ORDER BY ra.created_at
                    "#,
                )
                .bind(user_id)
                .bind(oid)
                .fetch_all(&self.pool)
                .await
            }
            None => {
                sqlx::query(
                    r#"
                    SELECT ra.id, ra.user_id, ra.role_id, ra.scope_type, ra.scope_id,
                           ra.assigned_by, ra.valid_from, ra.valid_until, ra.is_active,
                           ra.created_at
                    FROM role_assignments ra
                    WHERE ra.user_id = $1
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                    ORDER BY ra.created_at
                    "#,
                )
                .bind(user_id)
                .fetch_all(&self.pool)
                .await
            }
        }
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_role_assignment).collect())
    }

    async fn assign_role(
        &self,
        user_id: &str,
        role_id: &str,
        scope_type: &str,
        scope_id: Option<&str>,
        assigned_by: Option<&str>,
    ) -> Result<RoleAssignment, RbacError> {
        let id = format!("ra_{}", uuid::Uuid::new_v4());

        let row = sqlx::query(
            r#"
            INSERT INTO role_assignments (id, user_id, role_id, scope_type, scope_id, assigned_by, valid_from, is_active)
            VALUES ($1, $2, $3, $4, $5, $6, NOW(), TRUE)
            RETURNING id, user_id, role_id, scope_type, scope_id, assigned_by, valid_from, valid_until, is_active, created_at
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(role_id)
        .bind(scope_type)
        .bind(scope_id)
        .bind(assigned_by)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                RbacError::RoleAlreadyAssigned {
                    user_id: user_id.to_string(),
                    role_id: role_id.to_string(),
                }
            } else {
                RbacError::Database(e.to_string())
            }
        })?;

        Ok(row_to_role_assignment(&row))
    }

    async fn revoke_role(&self, assignment_id: &str) -> Result<(), RbacError> {
        let result = sqlx::query(
            r#"
            UPDATE role_assignments
            SET is_active = FALSE
            WHERE id = $1
            "#,
        )
        .bind(assignment_id)
        .execute(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(RbacError::RoleNotFound(assignment_id.to_string()));
        }

        Ok(())
    }

    async fn has_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError> {
        let row = match org_id {
            Some(oid) => {
                sqlx::query(
                    r#"
                    SELECT 1 as has_perm
                    FROM role_assignments ra
                    INNER JOIN role_permissions rp ON rp.role_id = ra.role_id
                    INNER JOIN permissions p ON p.id = rp.permission_id
                    WHERE ra.user_id = $1
                          AND p.name = $2
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                          AND (ra.scope_id = $3 OR ra.scope_type = 'system')
                    LIMIT 1
                    "#,
                )
                .bind(user_id)
                .bind(permission)
                .bind(oid)
                .fetch_optional(&self.pool)
                .await
            }
            None => {
                sqlx::query(
                    r#"
                    SELECT 1 as has_perm
                    FROM role_assignments ra
                    INNER JOIN role_permissions rp ON rp.role_id = ra.role_id
                    INNER JOIN permissions p ON p.id = rp.permission_id
                    WHERE ra.user_id = $1
                          AND p.name = $2
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                    LIMIT 1
                    "#,
                )
                .bind(user_id)
                .bind(permission)
                .fetch_optional(&self.pool)
                .await
            }
        }
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(row.is_some())
    }

    async fn create_role(&self, input: CreateRoleInput) -> Result<Role, RbacError> {
        if let Some(existing) = self
            .get_role_by_name(input.organization_id.as_deref(), &input.name)
            .await?
        {
            if existing.organization_id == input.organization_id {
                return Err(RbacError::RoleDuplicate {
                    name: input.name,
                    org_id: input.organization_id,
                });
            }
        }

        let id = format!("role_{}", uuid::Uuid::new_v4());

        let row = sqlx::query(
            r#"
            INSERT INTO roles (id, organization_id, name, display_name, description, role_type, is_enabled)
            VALUES ($1, $2, $3, $4, $5, 'custom', TRUE)
            RETURNING id, organization_id, name, display_name, description, role_type, is_enabled, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&input.organization_id)
        .bind(&input.name)
        .bind(&input.display_name)
        .bind(&input.description)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                RbacError::RoleDuplicate {
                    name: input.name.clone(),
                    org_id: input.organization_id.clone(),
                }
            } else {
                RbacError::Database(e.to_string())
            }
        })?;

        Ok(row_to_role(&row))
    }

    async fn update_role(&self, role_id: &str, input: UpdateRoleInput) -> Result<Role, RbacError> {
        let role = self
            .get_role_by_id(role_id)
            .await?
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }

        let row = sqlx::query(
            r#"
            UPDATE roles
            SET display_name = COALESCE($2, display_name),
                description = COALESCE($3, description),
                is_enabled = COALESCE($4, is_enabled),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, display_name, description, role_type, is_enabled, created_at, updated_at
            "#,
        )
        .bind(role_id)
        .bind(&input.display_name)
        .bind(&input.description)
        .bind(input.is_enabled)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(row_to_role(&row))
    }

    async fn delete_role(&self, role_id: &str) -> Result<(), RbacError> {
        let role = self
            .get_role_by_id(role_id)
            .await?
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }

        let count: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*) as count
            FROM role_assignments
            WHERE role_id = $1 AND is_active = TRUE
            "#,
        )
        .bind(role_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        if count.0 > 0 {
            return Err(RbacError::RoleInUse(role_id.to_string()));
        }

        sqlx::query("DELETE FROM role_permissions WHERE role_id = $1")
            .bind(role_id)
            .execute(&self.pool)
            .await
            .map_err(|e| RbacError::Database(e.to_string()))?;

        let result = sqlx::query("DELETE FROM roles WHERE id = $1")
            .bind(role_id)
            .execute(&self.pool)
            .await
            .map_err(|e| RbacError::Database(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(RbacError::RoleNotFound(role_id.to_string()));
        }

        Ok(())
    }

    async fn add_permission_to_role(
        &self,
        role_id: &str,
        permission_id: &str,
    ) -> Result<(), RbacError> {
        let role = self
            .get_role_by_id(role_id)
            .await?
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }

        sqlx::query(
            r#"
            INSERT INTO role_permissions (role_id, permission_id)
            VALUES ($1, $2)
            ON CONFLICT (role_id, permission_id) DO NOTHING
            "#,
        )
        .bind(role_id)
        .bind(permission_id)
        .execute(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(())
    }

    async fn remove_permission_from_role(
        &self,
        role_id: &str,
        permission_id: &str,
    ) -> Result<(), RbacError> {
        let role = self
            .get_role_by_id(role_id)
            .await?
            .ok_or_else(|| RbacError::RoleNotFound(role_id.to_string()))?;

        if role.is_builtin() {
            return Err(RbacError::CannotModifyBuiltin(role_id.to_string()));
        }

        sqlx::query(
            r#"
            DELETE FROM role_permissions
            WHERE role_id = $1 AND permission_id = $2
            "#,
        )
        .bind(role_id)
        .bind(permission_id)
        .execute(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_permission_by_name(&self, name: &str) -> Result<Option<Permission>, RbacError> {
        let row = sqlx::query(
            r#"
            SELECT id, resource_type, action, name, display_name, category, created_at
            FROM permissions
            WHERE name = $1
            "#,
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(row.map(|r| row_to_permission(&r)))
    }

    async fn has_permission_with_inheritance(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        project_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, RbacError> {
        let row = match (org_id, project_id) {
            (Some(oid), Some(pid)) => {
                sqlx::query(
                    r#"
                    SELECT 1 as has_perm
                    FROM role_assignments ra
                    INNER JOIN role_permissions rp ON rp.role_id = ra.role_id
                    INNER JOIN permissions p ON p.id = rp.permission_id
                    WHERE ra.user_id = $1
                          AND p.name = $2
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                          AND (
                              ra.scope_type = 'system'
                              OR (ra.scope_type = 'organization' AND ra.scope_id = $3)
                              OR (ra.scope_type = 'project' AND ra.scope_id = $4)
                          )
                    LIMIT 1
                    "#,
                )
                .bind(user_id)
                .bind(permission)
                .bind(oid)
                .bind(pid)
                .fetch_optional(&self.pool)
                .await
            }
            (Some(oid), None) => {
                sqlx::query(
                    r#"
                    SELECT 1 as has_perm
                    FROM role_assignments ra
                    INNER JOIN role_permissions rp ON rp.role_id = ra.role_id
                    INNER JOIN permissions p ON p.id = rp.permission_id
                    WHERE ra.user_id = $1
                          AND p.name = $2
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                          AND (ra.scope_type = 'system' OR ra.scope_id = $3)
                    LIMIT 1
                    "#,
                )
                .bind(user_id)
                .bind(permission)
                .bind(oid)
                .fetch_optional(&self.pool)
                .await
            }
            _ => {
                sqlx::query(
                    r#"
                    SELECT 1 as has_perm
                    FROM role_assignments ra
                    INNER JOIN role_permissions rp ON rp.role_id = ra.role_id
                    INNER JOIN permissions p ON p.id = rp.permission_id
                    WHERE ra.user_id = $1
                          AND p.name = $2
                          AND ra.is_active = TRUE
                          AND (ra.valid_until IS NULL OR ra.valid_until > NOW())
                          AND ra.valid_from <= NOW()
                          AND ra.scope_type = 'system'
                    LIMIT 1
                    "#,
                )
                .bind(user_id)
                .bind(permission)
                .fetch_optional(&self.pool)
                .await
            }
        }
        .map_err(|e| RbacError::Database(e.to_string()))?;

        Ok(row.is_some())
    }
}
