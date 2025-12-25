-- Row Level Security Policies for multi-tenant isolation
-- Migration: 013_rls_policies.sql

-- ============================================================
-- Session Context Functions
-- ============================================================

-- Function to set current user context
CREATE OR REPLACE FUNCTION set_current_user_context(
    p_user_id TEXT,
    p_organization_id TEXT DEFAULT NULL
) RETURNS VOID AS $$
BEGIN
    PERFORM set_config('app.current_user_id', p_user_id, true);
    PERFORM set_config('app.current_organization_id', COALESCE(p_organization_id, ''), true);
END;
$$ LANGUAGE plpgsql SECURITY DEFINER;

-- Function to get current user ID
CREATE OR REPLACE FUNCTION current_user_id() RETURNS TEXT AS $$
BEGIN
    RETURN NULLIF(current_setting('app.current_user_id', true), '');
END;
$$ LANGUAGE plpgsql STABLE;

-- Function to get current organization ID
CREATE OR REPLACE FUNCTION current_organization_id() RETURNS TEXT AS $$
BEGIN
    RETURN NULLIF(current_setting('app.current_organization_id', true), '');
END;
$$ LANGUAGE plpgsql STABLE;

-- Function to check if user is super admin
CREATE OR REPLACE FUNCTION is_super_admin() RETURNS BOOLEAN AS $$
DECLARE
    v_user_id TEXT;
BEGIN
    v_user_id := current_user_id();
    IF v_user_id IS NULL THEN
        RETURN FALSE;
    END IF;

    RETURN EXISTS (
        SELECT 1 FROM role_assignments ra
        JOIN roles r ON r.id = ra.role_id
        WHERE ra.user_id = v_user_id
          AND ra.is_active = TRUE
          AND r.name = 'super_admin'
          AND ra.scope_type = 'system'
    );
END;
$$ LANGUAGE plpgsql STABLE;

-- Function to check if user has access to organization
CREATE OR REPLACE FUNCTION has_org_access(p_org_id TEXT) RETURNS BOOLEAN AS $$
DECLARE
    v_user_id TEXT;
BEGIN
    v_user_id := current_user_id();
    IF v_user_id IS NULL THEN
        RETURN FALSE;
    END IF;

    -- Super admins have access to all orgs
    IF is_super_admin() THEN
        RETURN TRUE;
    END IF;

    -- Check if user is a member of the organization
    RETURN EXISTS (
        SELECT 1 FROM organization_members
        WHERE organization_id = p_org_id
          AND user_id = v_user_id
    );
END;
$$ LANGUAGE plpgsql STABLE;

-- ============================================================
-- Enable RLS on Tables
-- ============================================================

-- Users table (users can see themselves, admins see org members)
ALTER TABLE users ENABLE ROW LEVEL SECURITY;

-- Organizations table
ALTER TABLE organizations ENABLE ROW LEVEL SECURITY;

-- Organization members table
ALTER TABLE organization_members ENABLE ROW LEVEL SECURITY;

-- Projects table
ALTER TABLE projects ENABLE ROW LEVEL SECURITY;

-- API Keys table
ALTER TABLE api_keys ENABLE ROW LEVEL SECURITY;

-- Sessions table
ALTER TABLE sessions ENABLE ROW LEVEL SECURITY;

-- Role assignments table
ALTER TABLE role_assignments ENABLE ROW LEVEL SECURITY;

-- ============================================================
-- RLS Policies: Users
-- ============================================================

-- Users can see themselves
CREATE POLICY users_select_self ON users
    FOR SELECT
    USING (id = current_user_id());

-- Users can see members of their organizations
CREATE POLICY users_select_org_members ON users
    FOR SELECT
    USING (
        EXISTS (
            SELECT 1 FROM organization_members om1
            JOIN organization_members om2 ON om1.organization_id = om2.organization_id
            WHERE om1.user_id = id
              AND om2.user_id = current_user_id()
        )
    );

-- Super admins can see all users
CREATE POLICY users_select_super_admin ON users
    FOR SELECT
    USING (is_super_admin());

-- Users can update themselves
CREATE POLICY users_update_self ON users
    FOR UPDATE
    USING (id = current_user_id());

-- ============================================================
-- RLS Policies: Organizations
-- ============================================================

-- Users can see organizations they belong to
CREATE POLICY orgs_select_member ON organizations
    FOR SELECT
    USING (has_org_access(id));

-- Super admins can see all organizations
CREATE POLICY orgs_select_super_admin ON organizations
    FOR SELECT
    USING (is_super_admin());

-- Organization owners/admins can update their org
CREATE POLICY orgs_update_admin ON organizations
    FOR UPDATE
    USING (
        EXISTS (
            SELECT 1 FROM organization_members om
            JOIN role_assignments ra ON ra.user_id = om.user_id
            JOIN roles r ON r.id = ra.role_id
            WHERE om.organization_id = id
              AND om.user_id = current_user_id()
              AND ra.scope_id = id
              AND r.name IN ('owner', 'admin')
              AND ra.is_active = TRUE
        )
    );

-- ============================================================
-- RLS Policies: Organization Members
-- ============================================================

-- Users can see members of their organizations
CREATE POLICY org_members_select ON organization_members
    FOR SELECT
    USING (has_org_access(organization_id));

-- Admins can manage members
CREATE POLICY org_members_insert_admin ON organization_members
    FOR INSERT
    WITH CHECK (
        EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
              AND ra.scope_id = organization_id
              AND r.name IN ('owner', 'admin')
              AND ra.is_active = TRUE
        )
    );

CREATE POLICY org_members_delete_admin ON organization_members
    FOR DELETE
    USING (
        EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
              AND ra.scope_id = organization_id
              AND r.name IN ('owner', 'admin')
              AND ra.is_active = TRUE
        )
    );

-- ============================================================
-- RLS Policies: Projects
-- ============================================================

-- Users can see projects in their organizations
CREATE POLICY projects_select ON projects
    FOR SELECT
    USING (has_org_access(organization_id));

-- Admins can manage projects
CREATE POLICY projects_insert ON projects
    FOR INSERT
    WITH CHECK (has_org_access(organization_id));

CREATE POLICY projects_update ON projects
    FOR UPDATE
    USING (has_org_access(organization_id));

CREATE POLICY projects_delete ON projects
    FOR DELETE
    USING (
        EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
              AND ra.scope_id = organization_id
              AND r.name IN ('owner', 'admin')
              AND ra.is_active = TRUE
        )
    );

-- ============================================================
-- RLS Policies: API Keys
-- ============================================================

-- Users can see API keys they own or in their org
CREATE POLICY api_keys_select ON api_keys
    FOR SELECT
    USING (
        owner_id = current_user_id()
        OR has_org_access(organization_id)
    );

-- Users can create API keys in their org
CREATE POLICY api_keys_insert ON api_keys
    FOR INSERT
    WITH CHECK (
        owner_id = current_user_id()
        AND has_org_access(organization_id)
    );

-- Users can update their own API keys
CREATE POLICY api_keys_update ON api_keys
    FOR UPDATE
    USING (owner_id = current_user_id());

-- Users can delete their own API keys
CREATE POLICY api_keys_delete ON api_keys
    FOR DELETE
    USING (owner_id = current_user_id());

-- ============================================================
-- RLS Policies: Sessions
-- ============================================================

-- Users can only see their own sessions
CREATE POLICY sessions_select_self ON sessions
    FOR SELECT
    USING (user_id = current_user_id());

-- Users can only delete their own sessions
CREATE POLICY sessions_delete_self ON sessions
    FOR DELETE
    USING (user_id = current_user_id());

-- ============================================================
-- RLS Policies: Role Assignments
-- ============================================================

-- Users can see their own role assignments
CREATE POLICY role_assignments_select_self ON role_assignments
    FOR SELECT
    USING (user_id = current_user_id());

-- Admins can see role assignments in their org
CREATE POLICY role_assignments_select_admin ON role_assignments
    FOR SELECT
    USING (
        EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
              AND ra.scope_id = role_assignments.scope_id
              AND r.name IN ('owner', 'admin')
              AND ra.is_active = TRUE
        )
    );

-- Super admins can see all
CREATE POLICY role_assignments_select_super_admin ON role_assignments
    FOR SELECT
    USING (is_super_admin());

-- Admins can manage role assignments in their org
CREATE POLICY role_assignments_insert_admin ON role_assignments
    FOR INSERT
    WITH CHECK (
        EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
              AND ra.scope_id = scope_id
              AND r.name IN ('owner', 'admin')
              AND ra.is_active = TRUE
        )
        OR is_super_admin()
    );

-- ============================================================
-- Bypass for Service Accounts
-- ============================================================

-- Create a role for service accounts that bypasses RLS
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'orthic_service') THEN
        CREATE ROLE orthic_service NOLOGIN;
    END IF;
END
$$;

-- Grant bypass to service role
ALTER TABLE users FORCE ROW LEVEL SECURITY;
ALTER TABLE organizations FORCE ROW LEVEL SECURITY;
ALTER TABLE organization_members FORCE ROW LEVEL SECURITY;
ALTER TABLE projects FORCE ROW LEVEL SECURITY;
ALTER TABLE api_keys FORCE ROW LEVEL SECURITY;
ALTER TABLE sessions FORCE ROW LEVEL SECURITY;
ALTER TABLE role_assignments FORCE ROW LEVEL SECURITY;

-- Service account bypasses RLS
GRANT BYPASSRLS ON TABLE users TO orthic_service;
GRANT BYPASSRLS ON TABLE organizations TO orthic_service;
GRANT BYPASSRLS ON TABLE organization_members TO orthic_service;
GRANT BYPASSRLS ON TABLE projects TO orthic_service;
GRANT BYPASSRLS ON TABLE api_keys TO orthic_service;
GRANT BYPASSRLS ON TABLE sessions TO orthic_service;
GRANT BYPASSRLS ON TABLE role_assignments TO orthic_service;
