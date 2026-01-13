-- Gateway: Routes and Route Configs
-- Tables: routes, route_configs
--
-- Routes are the entry points for API requests, controlling rate limits.
-- RouteConfigs define the actual routing logic (strategy, targets) with versioning via tags.

-- ============================================================
-- Routes (Rate Limiting Buckets)
-- ============================================================
-- A Route is the externally visible name that users reference in their API calls.
-- Example: model="finance-bot" or model="finance-bot:dev"
-- All rate limiting happens at the Route level.

CREATE TABLE routes (
    id VARCHAR(32) PRIMARY KEY,
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    organization_id VARCHAR(64) NOT NULL,         -- Denormalized for efficient queries
    name VARCHAR(64) NOT NULL,                    -- The name users call: "finance-bot"
    description TEXT,                             -- Human-readable description

    -- Status
    enabled BOOLEAN NOT NULL DEFAULT true,
    metadata JSONB,

    -- Creator tracking
    creator_id VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(workspace_id, name)
);

CREATE INDEX idx_routes_workspace ON routes(workspace_id);
CREATE INDEX idx_routes_org ON routes(organization_id);
CREATE INDEX idx_routes_name ON routes(name);
CREATE INDEX idx_routes_creator ON routes(creator_id);
CREATE INDEX idx_routes_enabled ON routes(workspace_id, enabled) WHERE enabled = true;

-- ============================================================
-- Route Configs (Routing Logic with Versioning)
-- ============================================================
-- Each Route can have multiple RouteConfigs, identified by a tag.
-- The "latest" tag is the default when no tag is specified in the request.
-- Example tags: "latest", "dev", "canary", "v1.0", "experiment-a"

CREATE TABLE route_configs (
    id VARCHAR(32) PRIMARY KEY,
    route_id VARCHAR(32) NOT NULL REFERENCES routes(id) ON DELETE CASCADE,

    -- Tag for versioning
    tag VARCHAR(32) NOT NULL DEFAULT 'latest',    -- latest, dev, canary, v1.0

    -- Routing strategy
    strategy VARCHAR(32) NOT NULL DEFAULT 'single', -- single, fallback, weighted, round_robin

    -- Configuration content
    config_yaml TEXT NOT NULL,                    -- Full YAML configuration

    -- Denormalized cache of primary target for quick lookup
    -- (parsed from config_yaml, updated on save)
    primary_provider_id VARCHAR(32),              -- First/primary provider
    primary_model VARCHAR(255),                   -- First/primary model

    -- Status
    is_active BOOLEAN NOT NULL DEFAULT true,
    metadata JSONB,

    -- Creator tracking
    creator_id VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(route_id, tag)
);

CREATE INDEX idx_route_configs_route ON route_configs(route_id);
CREATE INDEX idx_route_configs_tag ON route_configs(route_id, tag);
CREATE INDEX idx_route_configs_active ON route_configs(route_id, is_active) WHERE is_active = true;
CREATE INDEX idx_route_configs_provider ON route_configs(primary_provider_id);
CREATE INDEX idx_route_configs_creator ON route_configs(creator_id);

-- ============================================================
-- Helpful View: Active Route with Default Config
-- ============================================================
-- Join routes with their 'latest' config for common queries

CREATE OR REPLACE VIEW routes_with_default_config AS
SELECT
    r.id,
    r.workspace_id,
    r.organization_id,
    r.name,
    r.description,
    r.enabled,
    r.metadata,
    r.created_at,
    r.updated_at,
    rc.id AS config_id,
    rc.strategy,
    rc.config_yaml,
    rc.primary_provider_id,
    rc.primary_model
FROM routes r
LEFT JOIN route_configs rc ON r.id = rc.route_id
    AND rc.tag = 'latest'
    AND rc.is_active = true;

-- ============================================================
-- Comments
-- ============================================================
COMMENT ON TABLE routes IS 'Route entry points for API requests. Rate limiting happens at this level.';
COMMENT ON TABLE route_configs IS 'Versioned routing configurations for routes. Each route can have multiple configs with different tags.';
COMMENT ON COLUMN routes.name IS 'The name users reference in API calls, e.g., model="finance-bot"';
COMMENT ON COLUMN route_configs.tag IS 'Version tag for the config. "latest" is the default when no tag specified in request.';
COMMENT ON COLUMN route_configs.strategy IS 'Routing strategy: single (one target), fallback (try in order), weighted (percentage-based), round_robin (rotate)';
COMMENT ON COLUMN route_configs.config_yaml IS 'Full YAML configuration defining targets and routing behavior';
