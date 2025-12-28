-- Orthic User Schema
-- User authentication, RBAC, and SSO tables for orthic-user crate.
-- This migration builds on 001_init.sql which already defines organizations and organization_members.

-- ============================================================
-- Users
-- ============================================================
CREATE TABLE users (
    id VARCHAR(64) PRIMARY KEY,                    -- usr_xxx (UUID)
    email VARCHAR(255) NOT NULL UNIQUE,            -- Primary email
    email_verified BOOLEAN NOT NULL DEFAULT FALSE,
    display_name VARCHAR(255),
    avatar_url TEXT,
    locale VARCHAR(16) NOT NULL DEFAULT 'en-US',
    phone VARCHAR(32),                              -- E.164 format
    phone_verified BOOLEAN NOT NULL DEFAULT FALSE,
    mfa_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    mfa_secret TEXT,                                -- TOTP secret (encrypted)
    status VARCHAR(32) NOT NULL DEFAULT 'pending', -- pending, active, suspended, locked
    failed_login_count INT NOT NULL DEFAULT 0,
    locked_until TIMESTAMPTZ,
    last_login_at TIMESTAMPTZ,
    last_login_ip VARCHAR(45),                      -- IPv4/IPv6
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ                          -- Soft delete
);

CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_phone ON users(phone) WHERE phone IS NOT NULL;
CREATE INDEX idx_users_status ON users(status);
CREATE INDEX idx_users_deleted ON users(deleted_at) WHERE deleted_at IS NOT NULL;

-- ============================================================
-- User Passwords
-- Separate table for security (can be excluded from general user queries)
-- ============================================================
CREATE TABLE user_passwords (
    user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL,                    -- Argon2id hash
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ============================================================
-- User Sessions (for refresh token tracking)
-- ============================================================
CREATE TABLE user_sessions (
    id VARCHAR(64) PRIMARY KEY,                     -- sess_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(128) NOT NULL,               -- SHA-256 of refresh token
    token_family VARCHAR(64) NOT NULL,              -- For rotation detection
    auth_method VARCHAR(32) NOT NULL,               -- password, sso, phone, social
    organization_id VARCHAR(32),                    -- Current org context (optional)
    ip_address VARCHAR(45),
    user_agent TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    last_active_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_sessions_user ON user_sessions(user_id);
CREATE INDEX idx_sessions_token_hash ON user_sessions(token_hash);
CREATE INDEX idx_sessions_family ON user_sessions(token_family);
CREATE INDEX idx_sessions_active ON user_sessions(user_id, revoked_at) WHERE revoked_at IS NULL;

-- ============================================================
-- Projects (within organizations)
-- ============================================================
CREATE TABLE projects (
    id VARCHAR(64) PRIMARY KEY,                     -- proj_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    description TEXT,
    owner_user_id VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    metadata JSONB DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ,
    UNIQUE(organization_id, name)
);

CREATE INDEX idx_projects_org ON projects(organization_id);
CREATE INDEX idx_projects_owner ON projects(owner_user_id) WHERE owner_user_id IS NOT NULL;

-- ============================================================
-- Project Members
-- ============================================================
CREATE TABLE project_members (
    id VARCHAR(64) PRIMARY KEY,                     -- pm_xxx
    project_id VARCHAR(64) NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role VARCHAR(32) NOT NULL DEFAULT 'member',     -- owner, admin, member, viewer
    invited_by VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(project_id, user_id)
);

CREATE INDEX idx_project_members_project ON project_members(project_id);
CREATE INDEX idx_project_members_user ON project_members(user_id);

-- ============================================================
-- Organization Invitations
-- ============================================================
CREATE TABLE organization_invitations (
    id VARCHAR(64) PRIMARY KEY,                     -- inv_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL UNIQUE,               -- Secure random code
    role VARCHAR(32) NOT NULL DEFAULT 'member',
    email VARCHAR(255),                              -- Optional: restrict to email
    max_uses INT,                                    -- Optional: max uses
    use_count INT NOT NULL DEFAULT 0,
    created_by VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_invitations_org ON organization_invitations(organization_id);
CREATE INDEX idx_invitations_code ON organization_invitations(code);
CREATE INDEX idx_invitations_email ON organization_invitations(email) WHERE email IS NOT NULL;

-- ============================================================
-- Identity Providers (SSO)
-- ============================================================
CREATE TABLE identity_providers (
    id VARCHAR(64) PRIMARY KEY,                     -- idp_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    protocol VARCHAR(16) NOT NULL,                  -- oidc, saml
    status VARCHAR(32) NOT NULL DEFAULT 'inactive', -- inactive, active, disabled

    -- OIDC Configuration
    oidc_issuer_url TEXT,
    oidc_client_id VARCHAR(255),
    oidc_client_secret TEXT,                        -- Encrypted
    oidc_scopes TEXT[] DEFAULT '{"openid", "email", "profile"}',

    -- SAML Configuration
    saml_entity_id VARCHAR(255),
    saml_sso_url TEXT,
    saml_certificate TEXT,                          -- PEM format
    saml_nameid_format VARCHAR(255) DEFAULT 'urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress',
    saml_sign_requests BOOLEAN DEFAULT FALSE,

    -- Provisioning
    auto_provision_users BOOLEAN DEFAULT TRUE,
    default_role_id VARCHAR(64),
    email_domains TEXT[],                           -- Restrict to domains

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_idp_org ON identity_providers(organization_id);
CREATE INDEX idx_idp_status ON identity_providers(status) WHERE status = 'active';

-- ============================================================
-- User Identities (SSO-linked identities)
-- ============================================================
CREATE TABLE user_identities (
    id VARCHAR(64) PRIMARY KEY,                     -- uid_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider_id VARCHAR(64) NOT NULL REFERENCES identity_providers(id) ON DELETE CASCADE,
    subject VARCHAR(255) NOT NULL,                  -- IdP's subject identifier
    email VARCHAR(255),
    raw_profile JSONB,
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider_id, subject)
);

CREATE INDEX idx_user_identities_user ON user_identities(user_id);
CREATE INDEX idx_user_identities_provider ON user_identities(provider_id);

-- ============================================================
-- Social Accounts (Google, GitHub, WeChat, Apple)
-- ============================================================
CREATE TABLE social_accounts (
    id VARCHAR(64) PRIMARY KEY,                     -- sa_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(32) NOT NULL,                  -- google, github, wechat, apple
    provider_user_id VARCHAR(255) NOT NULL,
    email VARCHAR(255),
    display_name VARCHAR(255),
    avatar_url TEXT,
    access_token TEXT,                              -- Encrypted (optional, for API access)
    refresh_token TEXT,                             -- Encrypted (optional)
    token_expires_at TIMESTAMPTZ,
    raw_profile JSONB,
    wechat_union_id VARCHAR(255),                   -- WeChat cross-app ID
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider, provider_user_id)
);

CREATE INDEX idx_social_user ON social_accounts(user_id);
CREATE INDEX idx_social_provider ON social_accounts(provider, provider_user_id);
CREATE INDEX idx_social_wechat ON social_accounts(wechat_union_id) WHERE wechat_union_id IS NOT NULL;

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
-- Password Reset Tokens
-- ============================================================
CREATE TABLE password_reset_tokens (
    id VARCHAR(64) PRIMARY KEY,                     -- prt_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(128) NOT NULL,               -- SHA-256 hash
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_pwd_reset_user ON password_reset_tokens(user_id);
CREATE INDEX idx_pwd_reset_token ON password_reset_tokens(token_hash);

-- ============================================================
-- Phone Verification Codes
-- ============================================================
CREATE TABLE phone_verifications (
    id VARCHAR(64) PRIMARY KEY,                     -- pvc_xxx
    phone VARCHAR(32) NOT NULL,
    code_hash VARCHAR(128) NOT NULL,                -- SHA-256 hash
    purpose VARCHAR(32) NOT NULL,                   -- login, registration, verification
    attempts INT NOT NULL DEFAULT 0,
    expires_at TIMESTAMPTZ NOT NULL,
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_phone_verify_phone ON phone_verifications(phone);
CREATE INDEX idx_phone_verify_expires ON phone_verifications(expires_at);

-- ============================================================
-- Authentication Audit Logs
-- ============================================================
CREATE TABLE auth_audit_logs (
    id VARCHAR(64) PRIMARY KEY,                     -- aal_xxx
    event_type VARCHAR(64) NOT NULL,                -- login_success, login_failed, etc.
    user_id VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE SET NULL,
    details JSONB DEFAULT '{}',
    ip_address VARCHAR(45),
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_auth_audit_type ON auth_audit_logs(event_type, created_at);
CREATE INDEX idx_auth_audit_user ON auth_audit_logs(user_id, created_at) WHERE user_id IS NOT NULL;
CREATE INDEX idx_auth_audit_org ON auth_audit_logs(organization_id, created_at) WHERE organization_id IS NOT NULL;
CREATE INDEX idx_auth_audit_created ON auth_audit_logs(created_at);

-- ============================================================
-- Update organization_members to reference users table
-- ============================================================
ALTER TABLE organization_members
    ADD CONSTRAINT fk_org_members_user FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

-- ============================================================
-- Insert Built-in Roles
-- ============================================================
INSERT INTO roles (id, organization_id, name, display_name, description, role_type) VALUES
    ('role_super_admin', NULL, 'super_admin', 'Super Admin', 'Platform-wide super administrator', 'builtin'),
    ('role_owner', NULL, 'owner', 'Owner', 'Organization owner with full control', 'builtin'),
    ('role_admin', NULL, 'admin', 'Admin', 'Organization administrator', 'builtin'),
    ('role_member', NULL, 'member', 'Member', 'Regular organization member', 'builtin'),
    ('role_viewer', NULL, 'viewer', 'Viewer', 'Read-only access', 'builtin');

-- ============================================================
-- Insert Built-in Permissions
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
    ('perm_settings_update', 'settings', 'update', 'settings.update', 'Update settings', 'admin');

-- ============================================================
-- Assign Permissions to Built-in Roles
-- ============================================================

-- Super Admin: All permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_super_admin', id FROM permissions;

-- Owner: All permissions (within organization scope)
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_owner', id FROM permissions;

-- Admin: Most permissions except org deletion and billing management
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_admin', id FROM permissions
WHERE name NOT IN ('organization.delete', 'billing.manage');

-- Member: Use endpoints, manage own API keys, view usage
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_member', id FROM permissions
WHERE name IN (
    'endpoint.read', 'endpoint.use',
    'api_key.create', 'api_key.read', 'api_key.update', 'api_key.delete',
    'provider.read',
    'usage.read',
    'organization.read'
);

-- Viewer: Read-only access
INSERT INTO role_permissions (role_id, permission_id)
SELECT 'role_viewer', id FROM permissions
WHERE action = 'read';
