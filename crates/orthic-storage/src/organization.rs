//! Organization storage operations for multi-tenancy.

use crate::id::{gen_id, IdPrefix};
use crate::models::{
    Organization, OrganizationChangeset, OrganizationMember, OrganizationMemberChangeset, Team,
    TeamChangeset, TeamMember, TeamMemberChangeset,
};
use crate::{DbPool, StorageError};

const ORG_COLUMNS: &str = "id, name, slug, owner_user_id, org_type, description, logo_url, \
    website, settings, max_members, max_routes, max_api_keys, \
    allowed_email_domains, security_policy, sso_required, status, \
    deleted_at, created_at, updated_at";

/// Storage operations for organizations and teams.
#[derive(Clone)]
pub struct OrganizationStore {
    pool: DbPool,
}

impl OrganizationStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    // ========================================================
    // Organization operations
    // ========================================================

    pub async fn list_organizations(
        &self,
        user_id: &str,
    ) -> Result<Vec<Organization>, StorageError> {
        sqlx::query_as::<_, Organization>(
            r#"
            SELECT o.id, o.name, o.slug, o.owner_user_id, o.org_type,
                   o.description, o.logo_url, o.website, o.settings,
                   o.max_members, o.max_routes, o.max_api_keys,
                   o.allowed_email_domains, o.security_policy, o.sso_required,
                   o.status, o.deleted_at, o.created_at, o.updated_at
            FROM organizations o
            LEFT JOIN organization_members m ON o.id = m.organization_id
            WHERE o.owner_user_id = $1 OR m.user_id = $1
            GROUP BY o.id
            ORDER BY o.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn get_organization(&self, id: &str) -> Result<Organization, StorageError> {
        sqlx::query_as::<_, Organization>(
            &format!("SELECT {ORG_COLUMNS} FROM organizations WHERE id = $1"),
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("organization: {id}")))
    }

    pub async fn get_organization_by_slug(&self, slug: &str) -> Result<Organization, StorageError> {
        sqlx::query_as::<_, Organization>(
            &format!("SELECT {ORG_COLUMNS} FROM organizations WHERE slug = $1"),
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("organization slug: {slug}")))
    }

    pub async fn create_organization(
        &self,
        o: OrganizationChangeset,
    ) -> Result<Organization, StorageError> {
        let id = gen_id(IdPrefix::Organization);
        sqlx::query_as::<_, Organization>(
            r#"
            INSERT INTO organizations
                (id, name, slug, owner_user_id, settings, max_members, max_routes, max_api_keys)
            VALUES ($1, $2, $3, $4, $5, COALESCE($6, 100), COALESCE($7, 50), COALESCE($8, 100))
            RETURNING id, name, slug, owner_user_id, org_type, description,
                      logo_url, website, settings, max_members, max_routes, max_api_keys,
                      allowed_email_domains, security_policy, sso_required,
                      status, deleted_at, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&o.name)
        .bind(&o.slug)
        .bind(&o.owner_user_id)
        .bind(&o.settings)
        .bind(o.max_members)
        .bind(o.max_routes)
        .bind(o.max_api_keys)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn update_organization(
        &self,
        id: &str,
        name: Option<&str>,
        settings: Option<serde_json::Value>,
        status: Option<&str>,
    ) -> Result<Organization, StorageError> {
        sqlx::query_as::<_, Organization>(
            r#"
            UPDATE organizations
            SET name = COALESCE($2, name),
                settings = COALESCE($3, settings),
                status = COALESCE($4, status),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, name, slug, owner_user_id, org_type, description,
                      logo_url, website, settings, max_members, max_routes, max_api_keys,
                      allowed_email_domains, security_policy, sso_required,
                      status, deleted_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(settings)
        .bind(status)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("organization: {id}")))
    }

    pub async fn delete_organization(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM organizations WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("organization: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // Organization Member operations
    // ========================================================

    pub async fn list_organization_members(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        sqlx::query_as::<_, OrganizationMember>(
            r#"
            SELECT id, organization_id, user_id, role_id, invited_by, joined_at,
                   created_at, updated_at
            FROM organization_members
            WHERE organization_id = $1
            ORDER BY created_at
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn get_organization_member(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<OrganizationMember, StorageError> {
        sqlx::query_as::<_, OrganizationMember>(
            r#"
            SELECT id, organization_id, user_id, role_id, invited_by, joined_at,
                   created_at, updated_at
            FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("member: {user_id} in org: {org_id}")))
    }

    pub async fn add_organization_member(
        &self,
        m: OrganizationMemberChangeset,
    ) -> Result<OrganizationMember, StorageError> {
        let id = gen_id(IdPrefix::OrganizationMember);
        sqlx::query_as::<_, OrganizationMember>(
            r#"
            INSERT INTO organization_members (id, organization_id, user_id, role_id, invited_by, joined_at)
            VALUES ($1, $2, $3, $4, $5, COALESCE($6, NOW()))
            RETURNING id, organization_id, user_id, role_id, invited_by, joined_at,
                      created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&m.organization_id)
        .bind(&m.user_id)
        .bind(&m.role_id)
        .bind(&m.invited_by)
        .bind(m.joined_at)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn update_member_role(
        &self,
        org_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<OrganizationMember, StorageError> {
        sqlx::query_as::<_, OrganizationMember>(
            r#"
            UPDATE organization_members
            SET role_id = $3, updated_at = NOW()
            WHERE organization_id = $1 AND user_id = $2
            RETURNING id, organization_id, user_id, role_id, invited_by, joined_at,
                      created_at, updated_at
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .bind(role_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("member: {user_id} in org: {org_id}")))
    }

    pub async fn remove_organization_member(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<(), StorageError> {
        let result = sqlx::query(
            "DELETE FROM organization_members WHERE organization_id = $1 AND user_id = $2",
        )
        .bind(org_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!(
                "member: {user_id} in org: {org_id}"
            )));
        }
        Ok(())
    }

    /// Check if user has access to organization (owner or member).
    pub async fn has_access(&self, org_id: &str, user_id: &str) -> Result<bool, StorageError> {
        let row: Option<(i64,)> = sqlx::query_as(
            r#"
            SELECT 1 as has_access FROM organizations WHERE id = $1 AND owner_user_id = $2
            UNION
            SELECT 1 FROM organization_members WHERE organization_id = $1 AND user_id = $2
            LIMIT 1
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    /// Get user's role_id in organization (returns "owner" for org owner, or role_id for members).
    pub async fn get_user_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, StorageError> {
        // Check if owner first
        let org: Option<Organization> = sqlx::query_as(
            &format!("SELECT {ORG_COLUMNS} FROM organizations WHERE id = $1 AND owner_user_id = $2"),
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        if org.is_some() {
            return Ok(Some("owner".to_string()));
        }

        // Check member role_id
        let member = self.get_organization_member(org_id, user_id).await;
        match member {
            Ok(m) => Ok(Some(m.role_id)),
            Err(StorageError::NotFound(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    // ========================================================
    // Team operations
    // ========================================================

    pub async fn list_teams(&self, org_id: &str) -> Result<Vec<Team>, StorageError> {
        sqlx::query_as::<_, Team>(
            r#"
            SELECT id, organization_id, name, description, created_at, updated_at
            FROM teams
            WHERE organization_id = $1
            ORDER BY name
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn get_team(&self, id: &str) -> Result<Team, StorageError> {
        sqlx::query_as::<_, Team>(
            r#"
            SELECT id, organization_id, name, description, created_at, updated_at
            FROM teams
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("team: {id}")))
    }

    pub async fn create_team(&self, t: TeamChangeset) -> Result<Team, StorageError> {
        let id = gen_id(IdPrefix::Team);
        sqlx::query_as::<_, Team>(
            r#"
            INSERT INTO teams (id, organization_id, name, description)
            VALUES ($1, $2, $3, $4)
            RETURNING id, organization_id, name, description, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&t.organization_id)
        .bind(&t.name)
        .bind(&t.description)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn update_team(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<Team, StorageError> {
        sqlx::query_as::<_, Team>(
            r#"
            UPDATE teams
            SET name = COALESCE($2, name),
                description = COALESCE($3, description),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, description, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(description)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("team: {id}")))
    }

    pub async fn delete_team(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM teams WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("team: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // Team Member operations
    // ========================================================

    pub async fn list_team_members(&self, team_id: &str) -> Result<Vec<TeamMember>, StorageError> {
        sqlx::query_as::<_, TeamMember>(
            r#"
            SELECT id, team_id, user_id, role, created_at
            FROM team_members
            WHERE team_id = $1
            ORDER BY created_at
            "#,
        )
        .bind(team_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn add_team_member(
        &self,
        m: TeamMemberChangeset,
    ) -> Result<TeamMember, StorageError> {
        let id = gen_id(IdPrefix::TeamMember);
        sqlx::query_as::<_, TeamMember>(
            r#"
            INSERT INTO team_members (id, team_id, user_id, role)
            VALUES ($1, $2, $3, COALESCE($4, 'member'))
            RETURNING id, team_id, user_id, role, created_at
            "#,
        )
        .bind(&id)
        .bind(&m.team_id)
        .bind(&m.user_id)
        .bind(&m.role)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn remove_team_member(
        &self,
        team_id: &str,
        user_id: &str,
    ) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM team_members WHERE team_id = $1 AND user_id = $2")
            .bind(team_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!(
                "member: {user_id} in team: {team_id}"
            )));
        }
        Ok(())
    }

    /// Get all teams a user belongs to in an organization.
    pub async fn get_user_teams(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Vec<Team>, StorageError> {
        sqlx::query_as::<_, Team>(
            r#"
            SELECT t.id, t.organization_id, t.name, t.description, t.created_at, t.updated_at
            FROM teams t
            INNER JOIN team_members tm ON t.id = tm.team_id
            WHERE t.organization_id = $1 AND tm.user_id = $2
            ORDER BY t.name
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Check if a user is a member of a specific team.
    pub async fn is_team_member(&self, team_id: &str, user_id: &str) -> Result<bool, StorageError> {
        let row: Option<(i64,)> = sqlx::query_as(
            r#"
            SELECT 1 as is_member
            FROM team_members
            WHERE team_id = $1 AND user_id = $2
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    /// Check if a user has access to a team (is a team member or org admin/owner).
    /// This provides more flexible access control for team resources.
    pub async fn has_team_access(
        &self,
        team_id: &str,
        user_id: &str,
    ) -> Result<bool, StorageError> {
        // First check if user is a direct team member
        if self.is_team_member(team_id, user_id).await? {
            return Ok(true);
        }

        // Get the team's organization
        let team = self.get_team(team_id).await?;

        // Check if user is an org owner or admin (they have access to all teams)
        let role = self.get_user_role(&team.organization_id, user_id).await?;
        match role.as_deref() {
            Some("owner") | Some("admin") => Ok(true),
            _ => Ok(false),
        }
    }
}
