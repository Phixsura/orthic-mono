-- Gateway: Dashboard Projects and Custom Dashboards
-- Tables: dashboard_projects, custom_dashboards
--
-- Dashboard projects are folders for organizing custom dashboards.
-- Custom dashboards store the full dashboard content as JSONB for flexibility
-- and Grafana JSON compatibility.

-- ============================================================
-- Dashboard Projects (Folders)
-- ============================================================
-- Projects are top-level folders that contain dashboards.
-- Single-level hierarchy: Project -> Dashboards (no nested folders)

CREATE TABLE dashboard_projects (
    id VARCHAR(64) PRIMARY KEY,                   -- dp_xxx
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    organization_id VARCHAR(64) NOT NULL,         -- Denormalized for efficient queries

    name VARCHAR(255) NOT NULL,
    description TEXT,

    -- Creator tracking
    creator_id VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(workspace_id, name)
);

CREATE INDEX idx_dashboard_projects_workspace ON dashboard_projects(workspace_id);
CREATE INDEX idx_dashboard_projects_org ON dashboard_projects(organization_id);
CREATE INDEX idx_dashboard_projects_creator ON dashboard_projects(creator_id);

-- ============================================================
-- Custom Dashboards
-- ============================================================
-- Dashboards store their full content as JSONB for:
-- - Flexibility: Panel types, options can evolve without schema changes
-- - Grafana compatibility: Easy import/export of Grafana JSON
-- - Atomic updates: Entire dashboard saved as one unit

CREATE TABLE custom_dashboards (
    id VARCHAR(64) PRIMARY KEY,                   -- db_xxx
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    organization_id VARCHAR(64) NOT NULL,         -- Denormalized for efficient queries

    -- Project association (NULL = standalone dashboard)
    project_id VARCHAR(64) REFERENCES dashboard_projects(id) ON DELETE CASCADE,

    -- Metadata (indexable for queries and listing)
    title VARCHAR(255) NOT NULL,
    description TEXT,
    tags TEXT[],                                  -- Array of tags for filtering

    -- Dashboard content (JSONB)
    -- Contains: time settings, panels[], rows[], variables[]
    content JSONB NOT NULL,

    -- Versioning for optimistic locking
    version INTEGER NOT NULL DEFAULT 1,

    -- Creator tracking
    creator_id VARCHAR(64) NOT NULL,
    updated_by VARCHAR(64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(workspace_id, project_id, title)
);

CREATE INDEX idx_dashboards_workspace ON custom_dashboards(workspace_id);
CREATE INDEX idx_dashboards_org ON custom_dashboards(organization_id);
CREATE INDEX idx_dashboards_project ON custom_dashboards(project_id);
CREATE INDEX idx_dashboards_creator ON custom_dashboards(creator_id);
CREATE INDEX idx_dashboards_tags ON custom_dashboards USING GIN(tags);
CREATE INDEX idx_dashboards_title ON custom_dashboards(workspace_id, title);

-- ============================================================
-- Dashboard Version History
-- ============================================================
-- Version history for rollback and audit trail.
-- Each save creates a version snapshot (up to configurable limit).

CREATE TABLE dashboard_versions (
    id VARCHAR(64) PRIMARY KEY,                   -- dv_xxx
    dashboard_id VARCHAR(64) NOT NULL REFERENCES custom_dashboards(id) ON DELETE CASCADE,

    -- Version metadata
    version INTEGER NOT NULL,                     -- Matches dashboard version at save time
    content JSONB NOT NULL,                       -- Full dashboard content snapshot
    message TEXT,                                 -- Optional commit message

    -- Creator tracking
    created_by VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(dashboard_id, version)
);

CREATE INDEX idx_dashboard_versions_dashboard ON dashboard_versions(dashboard_id);
CREATE INDEX idx_dashboard_versions_dashboard_version ON dashboard_versions(dashboard_id, version DESC);
CREATE INDEX idx_dashboard_versions_created_at ON dashboard_versions(created_at DESC);

-- ============================================================
-- Comments
-- ============================================================
COMMENT ON TABLE dashboard_projects IS 'Project folders for organizing custom dashboards. Single-level hierarchy.';
COMMENT ON TABLE custom_dashboards IS 'Custom monitoring dashboards with JSONB content for flexibility and Grafana compatibility.';
COMMENT ON TABLE dashboard_versions IS 'Dashboard version history for rollback and audit trail. Each save creates a snapshot.';
COMMENT ON COLUMN dashboard_projects.name IS 'Project folder name, unique within workspace.';
COMMENT ON COLUMN custom_dashboards.project_id IS 'Optional project folder. NULL means standalone dashboard.';
COMMENT ON COLUMN custom_dashboards.content IS 'Full dashboard content as JSONB: time settings, panels, rows, variables.';
COMMENT ON COLUMN custom_dashboards.tags IS 'Array of tags for filtering and categorization.';
COMMENT ON COLUMN custom_dashboards.version IS 'Version number for optimistic locking. Increment on each update.';
COMMENT ON COLUMN dashboard_versions.version IS 'Version number matching dashboard version at save time.';
COMMENT ON COLUMN dashboard_versions.content IS 'Full dashboard content snapshot at this version.';
COMMENT ON COLUMN dashboard_versions.message IS 'Optional commit message describing changes.';
