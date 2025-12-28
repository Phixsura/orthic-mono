-- Add user-focused fields to organizations table
-- These are needed by orthic-user for SSO, organization type, and soft delete

ALTER TABLE organizations
    ADD COLUMN IF NOT EXISTS description TEXT,
    ADD COLUMN IF NOT EXISTS org_type VARCHAR(32) NOT NULL DEFAULT 'team',
    ADD COLUMN IF NOT EXISTS sso_required BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS allowed_email_domains TEXT[],
    ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMPTZ;

-- Index for soft delete queries
CREATE INDEX IF NOT EXISTS idx_organizations_deleted_at ON organizations(deleted_at) WHERE deleted_at IS NULL;

-- Index for org_type queries
CREATE INDEX IF NOT EXISTS idx_organizations_org_type ON organizations(org_type);

COMMENT ON COLUMN organizations.description IS 'Human-readable description of the organization';
COMMENT ON COLUMN organizations.org_type IS 'Organization type: personal, team, enterprise';
COMMENT ON COLUMN organizations.sso_required IS 'Whether SSO is required for this organization';
COMMENT ON COLUMN organizations.allowed_email_domains IS 'Email domains allowed for SSO (e.g., [''company.com'', ''subdomain.company.com''])';
COMMENT ON COLUMN organizations.deleted_at IS 'Soft delete timestamp';
