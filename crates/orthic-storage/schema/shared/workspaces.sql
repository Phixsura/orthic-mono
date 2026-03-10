-- Shared: Workspaces
-- Tables: workspaces, workspace_members, workspace_invitations
--
-- Workspaces are the primary resource isolation unit within organizations.
-- They allow cross-team collaboration with independent member lists.
--
-- workspace_type:
--   - personal: Private workspace, no other members allowed
--   - team: Collaborative workspace, can invite members

-- ============================================================
-- Workspaces
-- ============================================================
CREATE TABLE workspaces (
    id VARCHAR(64) PRIMARY KEY,                   -- ws_xxx
    organization_id VARCHAR(64) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    slug VARCHAR(64) NOT NULL,                    -- URL-friendly identifier
    description TEXT,
    workspace_type VARCHAR(32) NOT NULL DEFAULT 'team',  -- personal, team
    environment VARCHAR(32) NOT NULL DEFAULT 'production',  -- production, staging, development
    is_default BOOLEAN NOT NULL DEFAULT FALSE,    -- One default workspace per org
    settings JSONB DEFAULT '{}',
    CONSTRAINT chk_workspace_type CHECK (workspace_type IN ('personal', 'team')),
    -- Quotas (inherit from org if NULL)
    max_routes INT,
    max_api_keys INT,
    max_providers INT,
    -- Creator tracking
    creator_id VARCHAR(64) NOT NULL,              -- User who created this workspace
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ,                       -- Soft delete
    UNIQUE(organization_id, slug)
);

CREATE INDEX idx_workspaces_org ON workspaces(organization_id);
CREATE INDEX idx_workspaces_slug ON workspaces(organization_id, slug);
CREATE INDEX idx_workspaces_creator ON workspaces(creator_id);
CREATE INDEX idx_workspaces_default ON workspaces(organization_id) WHERE is_default = TRUE;
CREATE INDEX idx_workspaces_env ON workspaces(organization_id, environment);
CREATE INDEX idx_workspaces_type ON workspaces(organization_id, workspace_type);

-- ============================================================
-- Workspace Members
-- ============================================================
CREATE TABLE workspace_members (
    id VARCHAR(64) PRIMARY KEY,                   -- wsm_xxx
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    user_id VARCHAR(64) NOT NULL,
    role_id VARCHAR(64) NOT NULL REFERENCES roles(id),
    team_id VARCHAR(32) REFERENCES teams(id),     -- Optional: track which team user is from
    invited_by VARCHAR(64),                       -- User who invited this member
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(workspace_id, user_id)
);

CREATE INDEX idx_workspace_members_workspace ON workspace_members(workspace_id);
CREATE INDEX idx_workspace_members_user ON workspace_members(user_id);
CREATE INDEX idx_workspace_members_team ON workspace_members(team_id) WHERE team_id IS NOT NULL;
CREATE INDEX idx_workspace_members_role ON workspace_members(role_id);

-- ============================================================
-- Workspace Invitations
-- ============================================================
-- Tracks pending invitations to workspaces.
-- Requires explicit confirmation from invitee.
--
-- status:
--   - pending: Invitation sent, waiting for response
--   - accepted: Invitee accepted the invitation
--   - rejected: Invitee rejected the invitation
--   - expired: Invitation expired without response
--   - cancelled: Inviter cancelled the invitation

CREATE TABLE workspace_invitations (
    id VARCHAR(64) PRIMARY KEY,                   -- wsi_xxx
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    inviter_id VARCHAR(64) NOT NULL,              -- User who sent the invitation
    invitee_email VARCHAR(255) NOT NULL,          -- Email of the person being invited
    invitee_user_id VARCHAR(64),                  -- User ID if already registered
    role_id VARCHAR(64) NOT NULL REFERENCES roles(id),  -- Role to assign on acceptance
    status VARCHAR(32) NOT NULL DEFAULT 'pending',
    message TEXT,                                 -- Optional message from inviter
    token VARCHAR(128) NOT NULL UNIQUE,           -- Secure token for email invitation link
    expires_at TIMESTAMPTZ NOT NULL,              -- Invitation expiration time
    responded_at TIMESTAMPTZ,                     -- When the invitee responded
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_invitation_status CHECK (status IN ('pending', 'accepted', 'rejected', 'expired', 'cancelled'))
);

-- Prevent duplicate pending invitations (filtered unique index, not constraint)
CREATE UNIQUE INDEX IF NOT EXISTS uq_pending_invitation
    ON workspace_invitations(workspace_id, invitee_email)
    WHERE status = 'pending';

CREATE INDEX idx_workspace_invitations_workspace ON workspace_invitations(workspace_id);
CREATE INDEX idx_workspace_invitations_invitee_email ON workspace_invitations(invitee_email);
CREATE INDEX idx_workspace_invitations_invitee_user ON workspace_invitations(invitee_user_id) WHERE invitee_user_id IS NOT NULL;
CREATE INDEX idx_workspace_invitations_token ON workspace_invitations(token);
CREATE INDEX idx_workspace_invitations_status ON workspace_invitations(status);
CREATE INDEX idx_workspace_invitations_expires ON workspace_invitations(expires_at) WHERE status = 'pending';
