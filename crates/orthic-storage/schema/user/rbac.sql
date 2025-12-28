-- User: RBAC (Role-Based Access Control)
-- Tables: roles, permissions, role_permissions, role_assignments, resource_permissions

-- ============================================================
-- RBAC: Roles
-- ============================================================
CREATE TABLE roles (
    id VARCHAR(64) PRIMARY KEY,                     -- role_xxx
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE CASCADE,  -- NULL = system role
    name VARCHAR(64) NOT NULL,
    display_name VARCHAR(255),
    description TEXT,
    role_type VARCHAR(32) NOT NULL DEFAULT 'custom', -- builtin, custom
    is_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, name)
);

CREATE INDEX idx_roles_org ON roles(organization_id);
CREATE INDEX idx_roles_type ON roles(role_type);

-- ============================================================
-- RBAC: Permissions
-- ============================================================
CREATE TABLE permissions (
    id VARCHAR(64) PRIMARY KEY,                     -- perm_xxx
    resource_type VARCHAR(64) NOT NULL,             -- endpoint, api_key, user, etc.
    action VARCHAR(32) NOT NULL,                    -- create, read, update, delete, use
    name VARCHAR(128) NOT NULL UNIQUE,              -- resource.action format
    display_name VARCHAR(255),
    category VARCHAR(32),                           -- gateway, admin, billing
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_permissions_resource ON permissions(resource_type);
CREATE INDEX idx_permissions_category ON permissions(category) WHERE category IS NOT NULL;

-- ============================================================
-- RBAC: Role-Permission Mapping
-- ============================================================
CREATE TABLE role_permissions (
    role_id VARCHAR(64) NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id VARCHAR(64) NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (role_id, permission_id)
);

CREATE INDEX idx_role_perms_role ON role_permissions(role_id);
CREATE INDEX idx_role_perms_perm ON role_permissions(permission_id);

-- ============================================================
-- RBAC: Role Assignments
-- ============================================================
CREATE TABLE role_assignments (
    id VARCHAR(64) PRIMARY KEY,                     -- ra_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id VARCHAR(64) NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    scope_type VARCHAR(32) NOT NULL,                -- organization, project, resource
    scope_id VARCHAR(64),                           -- org_id, proj_id, etc.
    assigned_by VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    valid_from TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    valid_until TIMESTAMPTZ,                        -- NULL = permanent
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(user_id, role_id, scope_type, scope_id)
);

CREATE INDEX idx_role_assign_user ON role_assignments(user_id);
CREATE INDEX idx_role_assign_role ON role_assignments(role_id);
CREATE INDEX idx_role_assign_scope ON role_assignments(scope_type, scope_id);
CREATE INDEX idx_role_assign_active ON role_assignments(user_id, is_active) WHERE is_active = TRUE;

-- ============================================================
-- RBAC: Resource-Level Permissions
-- ============================================================
CREATE TABLE resource_permissions (
    id VARCHAR(64) PRIMARY KEY,                     -- rp_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    resource_type VARCHAR(64) NOT NULL,
    resource_id VARCHAR(64) NOT NULL,
    action VARCHAR(32) NOT NULL,
    granted_by VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    valid_until TIMESTAMPTZ,                        -- NULL = permanent
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(user_id, resource_type, resource_id, action)
);

CREATE INDEX idx_res_perm_user ON resource_permissions(user_id);
CREATE INDEX idx_res_perm_resource ON resource_permissions(resource_type, resource_id);

-- ============================================================
-- Seed Data: Built-in Roles
-- ============================================================
INSERT INTO roles (id, organization_id, name, display_name, description, role_type) VALUES
    ('role_super_admin', NULL, 'super_admin', 'Super Admin', 'Platform-wide super administrator', 'builtin'),
    ('role_owner', NULL, 'owner', 'Owner', 'Organization owner with full control', 'builtin'),
    ('role_admin', NULL, 'admin', 'Admin', 'Organization administrator', 'builtin'),
    ('role_member', NULL, 'member', 'Member', 'Regular organization member', 'builtin'),
    ('role_viewer', NULL, 'viewer', 'Viewer', 'Read-only access', 'builtin')
ON CONFLICT (id) DO NOTHING;

-- ============================================================
-- Seed Data: Built-in Permissions
-- ============================================================
INSERT INTO permissions (id, resource_type, action, name, display_name, category) VALUES
    -- User management
    ('perm_user_create', 'user', 'create', 'user.create', 'Create users', 'admin'),
    ('perm_user_read', 'user', 'read', 'user.read', 'View users', 'admin'),
    ('perm_user_update', 'user', 'update', 'user.update', 'Update users', 'admin'),
    ('perm_user_delete', 'user', 'delete', 'user.delete', 'Delete users', 'admin'),

    -- Organization management
    ('perm_org_create', 'organization', 'create', 'organization.create', 'Create organizations', 'admin'),
    ('perm_org_read', 'organization', 'read', 'organization.read', 'View organization', 'admin'),
    ('perm_org_update', 'organization', 'update', 'organization.update', 'Update organization', 'admin'),
    ('perm_org_delete', 'organization', 'delete', 'organization.delete', 'Delete organization', 'admin'),
    ('perm_org_invite', 'organization', 'invite', 'organization.invite', 'Invite members', 'admin'),

    -- Endpoint management
    ('perm_endpoint_create', 'endpoint', 'create', 'endpoint.create', 'Create endpoints', 'gateway'),
    ('perm_endpoint_read', 'endpoint', 'read', 'endpoint.read', 'View endpoints', 'gateway'),
    ('perm_endpoint_update', 'endpoint', 'update', 'endpoint.update', 'Update endpoints', 'gateway'),
    ('perm_endpoint_delete', 'endpoint', 'delete', 'endpoint.delete', 'Delete endpoints', 'gateway'),
    ('perm_endpoint_use', 'endpoint', 'use', 'endpoint.use', 'Use endpoints for requests', 'gateway'),

    -- API Key management
    ('perm_apikey_create', 'api_key', 'create', 'api_key.create', 'Create API keys', 'gateway'),
    ('perm_apikey_read', 'api_key', 'read', 'api_key.read', 'View API keys', 'gateway'),
    ('perm_apikey_update', 'api_key', 'update', 'api_key.update', 'Update API keys', 'gateway'),
    ('perm_apikey_delete', 'api_key', 'delete', 'api_key.delete', 'Delete API keys', 'gateway'),

    -- Provider management
    ('perm_provider_create', 'provider', 'create', 'provider.create', 'Create providers', 'gateway'),
    ('perm_provider_read', 'provider', 'read', 'provider.read', 'View providers', 'gateway'),
    ('perm_provider_update', 'provider', 'update', 'provider.update', 'Update providers', 'gateway'),
    ('perm_provider_delete', 'provider', 'delete', 'provider.delete', 'Delete providers', 'gateway'),

    -- Billing
    ('perm_billing_read', 'billing', 'read', 'billing.read', 'View billing info', 'billing'),
    ('perm_billing_manage', 'billing', 'manage', 'billing.manage', 'Manage billing', 'billing'),

    -- Usage
    ('perm_usage_read', 'usage', 'read', 'usage.read', 'View usage stats', 'gateway'),

    -- Settings
    ('perm_settings_read', 'settings', 'read', 'settings.read', 'View settings', 'admin'),
    ('perm_settings_update', 'settings', 'update', 'settings.update', 'Update settings', 'admin')
ON CONFLICT (id) DO NOTHING;

-- ============================================================
-- Seed Data: Role-Permission Mappings
-- ============================================================

-- Super Admin: All permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_super_admin', id FROM permissions
ON CONFLICT DO NOTHING;

-- Owner: All permissions (within organization scope)
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_owner', id FROM permissions
ON CONFLICT DO NOTHING;

-- Admin: Most permissions except org deletion and billing management
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_admin', id FROM permissions
WHERE name NOT IN ('organization.delete', 'billing.manage')
ON CONFLICT DO NOTHING;

-- Member: Use endpoints, manage own API keys, view usage
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_member', id FROM permissions
WHERE name IN (
    'endpoint.read', 'endpoint.use',
    'api_key.create', 'api_key.read', 'api_key.update', 'api_key.delete',
    'provider.read',
    'usage.read',
    'organization.read'
)
ON CONFLICT DO NOTHING;

-- Viewer: Read-only access
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_viewer', id FROM permissions
WHERE action = 'read'
ON CONFLICT DO NOTHING;
