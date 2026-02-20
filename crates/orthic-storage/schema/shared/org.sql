-- Shared: Organizations
-- Tables: organizations, organization_members
--
-- org_type:
--   - platform: Default organization for all self-registered users (singleton)
--   - team: User-created organization for collaboration
--   - enterprise: Enterprise organization with SSO support

-- ============================================================
-- Organizations (multi-tenancy)
-- ============================================================
CREATE TABLE organizations (
    id VARCHAR(64) PRIMARY KEY,              -- org_xxx
    name VARCHAR(255) NOT NULL,
    slug VARCHAR(64) NOT NULL UNIQUE,        -- URL-friendly identifier
    owner_user_id VARCHAR(64) NOT NULL,      -- Organization owner
    org_type VARCHAR(32) NOT NULL DEFAULT 'team',  -- platform, team, enterprise
    description TEXT,
    logo_url TEXT,
    website TEXT,
    settings JSONB DEFAULT '{}',
    max_members INT DEFAULT 100,
    max_routes INT DEFAULT 50,
    max_api_keys INT DEFAULT 100,
    allowed_email_domains TEXT[],                  -- Allowed email domains for auto-join
    security_policy JSONB,                         -- Security settings
    sso_required BOOLEAN NOT NULL DEFAULT FALSE,   -- Require SSO login for members
    status VARCHAR(32) NOT NULL DEFAULT 'active',  -- active, suspended, deleted
    deleted_at TIMESTAMPTZ,                        -- Soft delete timestamp
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_org_type CHECK (org_type IN ('platform', 'team', 'enterprise'))
);

CREATE INDEX idx_organizations_slug ON organizations(slug);
CREATE INDEX idx_organizations_owner ON organizations(owner_user_id);
CREATE INDEX idx_organizations_type ON organizations(org_type);
CREATE INDEX idx_organizations_status ON organizations(status);

-- ============================================================
-- Organization Members
-- ============================================================
CREATE TABLE organization_members (
    id VARCHAR(32) PRIMARY KEY,
    organization_id VARCHAR(64) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id VARCHAR(64) NOT NULL,
    role_id VARCHAR(64) NOT NULL REFERENCES roles(id),  -- Reference to roles table
    invited_by VARCHAR(64),                      -- User who invited this member
    joined_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),-- When user joined
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, user_id)
);

CREATE INDEX idx_org_members_org ON organization_members(organization_id);
CREATE INDEX idx_org_members_user ON organization_members(user_id);
CREATE INDEX idx_org_members_role ON organization_members(role_id);
