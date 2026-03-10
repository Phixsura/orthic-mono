//! PostgreSQL implementation of OrganizationStore and ProjectStore.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};

use super::helpers::{is_unique_violation, row_to_organization};
use crate::error::UserError;
use crate::store::{
    CreateOrganization, CreateProject, ListOrgsOptions, OrganizationStore, ProjectStore,
    UpdateOrganization,
};
use crate::types::{
    Organization, OrganizationInvitation, OrganizationMember, Project, ProjectMember,
};

/// PostgreSQL implementation of OrganizationStore.
#[derive(Clone)]
pub struct PgOrganizationStore {
    pool: PgPool,
}

impl PgOrganizationStore {
    /// Create a new PostgreSQL organization store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl OrganizationStore for PgOrganizationStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Organization>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, slug, owner_user_id, org_type, description, logo_url,
                   website, settings, max_members, max_routes, max_api_keys,
                   allowed_email_domains, security_policy, sso_required, status,
                   deleted_at, created_at, updated_at
            FROM organizations
            WHERE id = $1 AND status != 'deleted'
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_organization(&r)))
    }

    async fn create(&self, org: CreateOrganization) -> Result<Organization, UserError> {
        let id = format!("org_{}", uuid::Uuid::new_v4());

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        sqlx::query(
            r#"
            INSERT INTO organizations (id, name, slug, owner_user_id, status)
            VALUES ($1, $2, $3, $4, 'active')
            "#,
        )
        .bind(&id)
        .bind(&org.name)
        .bind(
            org.description
                .clone()
                .unwrap_or_else(|| org.name.to_lowercase().replace(' ', "-")),
        )
        .bind(&org.owner_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        let member_id = format!("om_{}", &uuid::Uuid::new_v4().simple().to_string()[..24]);
        sqlx::query(
            r#"
            INSERT INTO organization_members (id, organization_id, user_id, role_id)
            VALUES ($1, $2, $3, 'role_org_owner')
            "#,
        )
        .bind(&member_id)
        .bind(&id)
        .bind(&org.owner_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(&id)
            .await?
            .ok_or_else(|| UserError::Internal("failed to fetch created organization".into()))
    }

    async fn update(
        &self,
        id: &str,
        update: UpdateOrganization,
    ) -> Result<Organization, UserError> {
        sqlx::query(
            r#"
            UPDATE organizations SET
                name = COALESCE($2, name),
                slug = COALESCE($3, slug),
                updated_at = NOW()
            WHERE id = $1 AND status != 'deleted'
            "#,
        )
        .bind(id)
        .bind(&update.name)
        .bind(&update.description)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(id)
            .await?
            .ok_or_else(|| UserError::OrganizationNotFound(id.into()))
    }

    async fn delete(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE organizations SET status = 'deleted', updated_at = NOW()
            WHERE id = $1 AND status != 'deleted'
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::OrganizationNotFound(id.into()));
        }

        Ok(())
    }

    async fn list(&self, options: ListOrgsOptions) -> Result<Vec<Organization>, UserError> {
        let mut query = String::from(
            r#"
            SELECT o.id, o.name, o.slug, o.owner_user_id, o.org_type, o.description, o.logo_url,
                   o.website, o.settings, o.max_members, o.max_routes, o.max_api_keys,
                   o.allowed_email_domains, o.security_policy, o.sso_required, o.status,
                   o.deleted_at, o.created_at, o.updated_at
            FROM organizations o
            WHERE o.status != 'deleted'
            "#,
        );
        let mut bindings: Vec<String> = vec![];
        let mut param_idx = 1;

        if let Some(ref user_id) = options.user_id {
            query.push_str(&format!(
                " AND o.id IN (SELECT organization_id FROM organization_members WHERE user_id = ${})",
                param_idx
            ));
            bindings.push(user_id.clone());
            param_idx += 1;
        }

        if let Some(ref search) = options.search {
            query.push_str(&format!(" AND o.name ILIKE ${}", param_idx));
            bindings.push(format!("%{}%", search));
            param_idx += 1;
        }

        query.push_str(&format!(
            " ORDER BY o.created_at DESC OFFSET ${} LIMIT ${}",
            param_idx,
            param_idx + 1
        ));

        let mut q = sqlx::query(&query);
        for binding in &bindings {
            q = q.bind(binding);
        }
        let sanitized_limit = crate::store::sanitize_limit(options.limit);
        let sanitized_offset = crate::store::sanitize_offset(options.offset);
        q = q.bind(sanitized_offset).bind(sanitized_limit);

        let rows = q
            .fetch_all(&self.pool)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows.iter().map(row_to_organization).collect())
    }

    async fn get_personal_workspace(
        &self,
        user_id: &str,
    ) -> Result<Option<Organization>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, slug, owner_user_id, org_type, description, logo_url,
                   website, settings, max_members, max_routes, max_api_keys,
                   allowed_email_domains, security_policy, sso_required, status,
                   deleted_at, created_at, updated_at
            FROM organizations
            WHERE owner_user_id = $1 AND status != 'deleted'
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_organization(&r)))
    }

    async fn get_platform_organization(&self) -> Result<Option<Organization>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, slug, owner_user_id, org_type, description, logo_url,
                   website, settings, max_members, max_routes, max_api_keys,
                   allowed_email_domains, security_policy, sso_required, status,
                   deleted_at, created_at, updated_at
            FROM organizations
            WHERE org_type = 'platform' AND status != 'deleted'
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_organization(&r)))
    }

    async fn get_members(&self, org_id: &str) -> Result<Vec<OrganizationMember>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, user_id, role_id, invited_by, joined_at, created_at, updated_at
            FROM organization_members
            WHERE organization_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .iter()
            .map(|r| OrganizationMember {
                id: r.get("id"),
                organization_id: r.get("organization_id"),
                user_id: r.get("user_id"),
                role_id: r.get("role_id"),
                invited_by: r.get("invited_by"),
                joined_at: r.get("joined_at"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
    }

    async fn add_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
        invited_by: Option<&str>,
    ) -> Result<OrganizationMember, UserError> {
        let id = format!("om_{}", &uuid::Uuid::new_v4().simple().to_string()[..24]);

        sqlx::query(
            r#"
            INSERT INTO organization_members (id, organization_id, user_id, role_id, invited_by)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(&id)
        .bind(org_id)
        .bind(user_id)
        .bind(role)
        .bind(invited_by)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                UserError::AlreadyExists(format!("member {}:{}", org_id, user_id))
            } else {
                UserError::Internal(e.to_string())
            }
        })?;

        let now = Utc::now();
        Ok(OrganizationMember {
            id,
            organization_id: org_id.into(),
            user_id: user_id.into(),
            role_id: role.into(),
            invited_by: invited_by.map(Into::into),
            joined_at: now,
            created_at: now,
            updated_at: now,
        })
    }

    async fn remove_member(&self, org_id: &str, user_id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            DELETE FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(format!(
                "member {}:{}",
                org_id, user_id
            )));
        }

        Ok(())
    }

    async fn update_member_role(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE organization_members SET role_id = $3, updated_at = NOW()
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(format!(
                "member {}:{}",
                org_id, user_id
            )));
        }

        Ok(())
    }

    async fn is_member(&self, org_id: &str, user_id: &str) -> Result<bool, UserError> {
        let row = sqlx::query(
            r#"
            SELECT 1 FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.is_some())
    }

    async fn get_member_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT role_id FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| r.get("role_id")))
    }

    async fn create_invitation(
        &self,
        org_id: &str,
        role: &str,
        email: Option<&str>,
        max_uses: Option<i32>,
        expires_at: Option<DateTime<Utc>>,
        created_by: &str,
    ) -> Result<OrganizationInvitation, UserError> {
        let id = format!("inv_{}", uuid::Uuid::new_v4());
        let code = format!("{}", uuid::Uuid::new_v4()).replace('-', "");

        sqlx::query(
            r#"
            INSERT INTO organization_invitations (id, organization_id, code, role, email, max_uses, expires_at, created_by)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(&id)
        .bind(org_id)
        .bind(&code)
        .bind(role)
        .bind(email)
        .bind(max_uses)
        .bind(expires_at)
        .bind(created_by)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(OrganizationInvitation {
            id,
            organization_id: org_id.into(),
            code,
            role: role.into(),
            email: email.map(Into::into),
            max_uses,
            use_count: 0,
            created_by: created_by.into(),
            expires_at,
            created_at: Utc::now(),
        })
    }

    async fn get_invitation_by_code(
        &self,
        code: &str,
    ) -> Result<Option<OrganizationInvitation>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, organization_id, code, role, email, max_uses, use_count,
                   created_by, expires_at, created_at
            FROM organization_invitations
            WHERE code = $1
            "#,
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| OrganizationInvitation {
            id: r.get("id"),
            organization_id: r.get("organization_id"),
            code: r.get("code"),
            role: r.get("role"),
            email: r.get("email"),
            max_uses: r.get("max_uses"),
            use_count: r.get("use_count"),
            created_by: r.get("created_by"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        }))
    }

    async fn use_invitation(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE organization_invitations SET use_count = use_count + 1
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn delete_invitation(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            DELETE FROM organization_invitations WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn list_invitations(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganizationInvitation>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, code, role, email, max_uses, use_count,
                   created_by, expires_at, created_at
            FROM organization_invitations
            WHERE organization_id = $1
              AND (expires_at IS NULL OR expires_at > NOW())
              AND (max_uses IS NULL OR use_count < max_uses)
            ORDER BY created_at DESC
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| OrganizationInvitation {
                id: r.get("id"),
                organization_id: r.get("organization_id"),
                code: r.get("code"),
                role: r.get("role"),
                email: r.get("email"),
                max_uses: r.get("max_uses"),
                use_count: r.get("use_count"),
                created_by: r.get("created_by"),
                expires_at: r.get("expires_at"),
                created_at: r.get("created_at"),
            })
            .collect())
    }
}

/// PostgreSQL implementation of ProjectStore.
#[derive(Clone)]
pub struct PgProjectStore {
    pool: PgPool,
}

impl PgProjectStore {
    /// Create a new PostgreSQL project store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProjectStore for PgProjectStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Project>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, organization_id, name, description, owner_user_id,
                   is_default, metadata, created_at, updated_at, deleted_at
            FROM projects
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| Project {
            id: r.get("id"),
            organization_id: r.get("organization_id"),
            name: r.get("name"),
            description: r.get("description"),
            owner_user_id: r.get("owner_user_id"),
            is_default: r.get("is_default"),
            metadata: r.get("metadata"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
            deleted_at: r.get("deleted_at"),
        }))
    }

    async fn create(&self, project: CreateProject) -> Result<Project, UserError> {
        let id = format!("proj_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO projects (id, organization_id, name, description, owner_user_id)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(&id)
        .bind(&project.organization_id)
        .bind(&project.name)
        .bind(&project.description)
        .bind(&project.owner_user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(&id)
            .await?
            .ok_or_else(|| UserError::Internal("failed to fetch created project".into()))
    }

    async fn delete(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE projects SET deleted_at = NOW(), updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn list_by_org(&self, org_id: &str) -> Result<Vec<Project>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, name, description, owner_user_id,
                   is_default, metadata, created_at, updated_at, deleted_at
            FROM projects
            WHERE organization_id = $1 AND deleted_at IS NULL
            ORDER BY created_at ASC
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .iter()
            .map(|r| Project {
                id: r.get("id"),
                organization_id: r.get("organization_id"),
                name: r.get("name"),
                description: r.get("description"),
                owner_user_id: r.get("owner_user_id"),
                is_default: r.get("is_default"),
                metadata: r.get("metadata"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                deleted_at: r.get("deleted_at"),
            })
            .collect())
    }

    async fn get_members(&self, project_id: &str) -> Result<Vec<ProjectMember>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, project_id, user_id, role, invited_by, created_at
            FROM project_members
            WHERE project_id = $1
            "#,
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .iter()
            .map(|r| ProjectMember {
                id: r.get("id"),
                project_id: r.get("project_id"),
                user_id: r.get("user_id"),
                role: r.get("role"),
                invited_by: r.get("invited_by"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    async fn add_member(
        &self,
        project_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<ProjectMember, UserError> {
        let id = format!("pm_{}", &uuid::Uuid::new_v4().simple().to_string()[..24]);

        sqlx::query(
            r#"
            INSERT INTO project_members (id, project_id, user_id, role)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(&id)
        .bind(project_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(ProjectMember {
            id,
            project_id: project_id.into(),
            user_id: user_id.into(),
            role: role.into(),
            invited_by: None,
            created_at: Utc::now(),
        })
    }

    async fn remove_member(&self, project_id: &str, user_id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            DELETE FROM project_members
            WHERE project_id = $1 AND user_id = $2
            "#,
        )
        .bind(project_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(format!(
                "member {}:{}",
                project_id, user_id
            )));
        }

        Ok(())
    }
}
