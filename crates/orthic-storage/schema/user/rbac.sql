-- User: RBAC (Role-Based Access Control)
-- Tables: roles
--
-- Simplified RBAC: permissions are stored directly in roles as an array.
-- This avoids complex joins while still supporting custom roles.

-- ============================================================
-- RBAC: Roles
-- ============================================================
CREATE TABLE roles (
    id VARCHAR(64) PRIMARY KEY,                     -- role_xxx
    organization_id VARCHAR(64) REFERENCES organizations(id) ON DELETE CASCADE,  -- NULL = system role
    name VARCHAR(64) NOT NULL,
    display_name VARCHAR(255),
    description TEXT,
    role_type VARCHAR(32) NOT NULL DEFAULT 'custom', -- builtin, custom
    scope_type VARCHAR(32) NOT NULL DEFAULT 'workspace',  -- organization, workspace
    permissions TEXT[] NOT NULL DEFAULT '{}',        -- Array of permission strings (e.g., 'endpoint.read')
    is_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, name)
);

CREATE INDEX idx_roles_org ON roles(organization_id);
CREATE INDEX idx_roles_type ON roles(role_type);
CREATE INDEX idx_roles_scope ON roles(scope_type);

-- ============================================================
-- Seed Data: Built-in Roles
-- ============================================================

-- Organization-level roles
INSERT INTO roles (id, organization_id, name, display_name, description, role_type, scope_type, permissions) VALUES
    -- Super Admin: Platform-wide administrator
    ('role_super_admin', NULL, 'super_admin', 'Super Admin', 'Platform-wide super administrator', 'builtin', 'organization',
     ARRAY['*']),

    -- Organization Owner: Full control of the organization
    ('role_org_owner', NULL, 'org_owner', 'Organization Owner', 'Organization owner with full control', 'builtin', 'organization',
     ARRAY['*']),

    -- Organization Admin: Manage all workspaces and teams
    ('role_org_admin', NULL, 'org_admin', 'Organization Admin', 'Organization administrator', 'builtin', 'organization',
     ARRAY[
         'org.read', 'org.update', 'org.invite',
         'workspace.*', 'team.*',
         'provider.*', 'endpoint.*', 'api_key.*',
         'chat_log.read', 'usage.read',
         'pii_rule.*', 'webhook.*',
         'billing.read', 'settings.*'
     ]),

    -- Organization Member: Basic org access, needs workspace membership
    ('role_org_member', NULL, 'org_member', 'Organization Member', 'Regular organization member', 'builtin', 'organization',
     ARRAY['org.read'])
ON CONFLICT (id) DO UPDATE SET
    permissions = EXCLUDED.permissions,
    display_name = EXCLUDED.display_name,
    description = EXCLUDED.description;

-- Workspace-level roles
INSERT INTO roles (id, organization_id, name, display_name, description, role_type, scope_type, permissions) VALUES
    -- Workspace Owner: Full control of the workspace
    ('role_ws_owner', NULL, 'ws_owner', 'Workspace Owner', 'Workspace owner with full control', 'builtin', 'workspace',
     ARRAY[
         'workspace.*',
         'provider.*', 'endpoint.*', 'api_key.*',
         'chat_log.read', 'usage.read',
         'pii_rule.*', 'webhook.*'
     ]),

    -- Workspace Admin: Manage resources and members
    ('role_ws_admin', NULL, 'ws_admin', 'Workspace Admin', 'Workspace administrator', 'builtin', 'workspace',
     ARRAY[
         'workspace.read', 'workspace.update', 'workspace.invite',
         'provider.*', 'endpoint.*', 'api_key.*',
         'chat_log.read', 'usage.read',
         'pii_rule.*', 'webhook.*'
     ]),

    -- Workspace Member: Use resources, manage own API keys
    ('role_ws_member', NULL, 'ws_member', 'Workspace Member', 'Workspace member', 'builtin', 'workspace',
     ARRAY[
         'workspace.read',
         'provider.read',
         'endpoint.read', 'endpoint.use',
         'api_key.create', 'api_key.read', 'api_key.update', 'api_key.delete',
         'chat_log.read', 'usage.read'
     ]),

    -- Workspace Viewer: Read-only access
    ('role_ws_viewer', NULL, 'ws_viewer', 'Workspace Viewer', 'Read-only access to workspace', 'builtin', 'workspace',
     ARRAY[
         'workspace.read',
         'provider.read',
         'endpoint.read',
         'api_key.read',
         'chat_log.read', 'usage.read'
     ])
ON CONFLICT (id) DO UPDATE SET
    permissions = EXCLUDED.permissions,
    display_name = EXCLUDED.display_name,
    description = EXCLUDED.description;

-- ============================================================
-- Permission Reference (for documentation, not enforced by FK)
-- ============================================================
-- Organization permissions:
--   org.read, org.update, org.delete, org.invite
--
-- Workspace permissions:
--   workspace.create, workspace.read, workspace.update, workspace.delete, workspace.invite
--
-- Team permissions:
--   team.create, team.read, team.update, team.delete, team.invite
--
-- Provider permissions:
--   provider.create, provider.read, provider.update, provider.delete
--
-- Endpoint permissions:
--   endpoint.create, endpoint.read, endpoint.update, endpoint.delete, endpoint.use
--
-- API Key permissions:
--   api_key.create, api_key.read, api_key.update, api_key.delete
--
-- Chat Log permissions:
--   chat_log.read
--
-- Usage permissions:
--   usage.read
--
-- PII Rule permissions:
--   pii_rule.create, pii_rule.read, pii_rule.update, pii_rule.delete
--
-- Webhook permissions:
--   webhook.create, webhook.read, webhook.update, webhook.delete
--
-- Billing permissions:
--   billing.read, billing.manage
--
-- Settings permissions:
--   settings.read, settings.update
--
-- Wildcard:
--   * = all permissions
--   resource.* = all actions on resource (e.g., endpoint.* = endpoint.create/read/update/delete/use)
