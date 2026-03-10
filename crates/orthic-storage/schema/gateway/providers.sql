-- Gateway: Model Providers and API Keys
-- Tables: model_providers, api_keys
--
-- Routes are defined in routes.sql
-- All resources belong to a workspace and track their creator.

-- ============================================================
-- Model Providers
-- ============================================================
CREATE TABLE model_providers (
    id VARCHAR(32) PRIMARY KEY,
    workspace_id VARCHAR(64) REFERENCES workspaces(id) ON DELETE CASCADE,
    organization_id VARCHAR(64),                  -- Denormalized for efficient queries
    name VARCHAR(255) NOT NULL,
    provider_type VARCHAR(64) NOT NULL,           -- openai, anthropic, deepseek, etc.
    mode VARCHAR(32) NOT NULL DEFAULT 'compatible', -- compatible, native
    base_url TEXT NOT NULL,
    api_key_encrypted TEXT,                       -- Encrypted API key
    api_key_nonce TEXT,                           -- Nonce for decryption
    custom_headers_encrypted TEXT,                -- Encrypted custom headers JSON
    custom_headers_nonce TEXT,                    -- Nonce for custom headers
    source VARCHAR(32) NOT NULL DEFAULT 'byok',   -- byok, platform
    key_selection_mode VARCHAR(20) DEFAULT 'weighted', -- weighted, round_robin, random, fallback, least_cost
    enabled BOOLEAN NOT NULL DEFAULT true,
    metadata JSONB,
    -- Creator tracking
    creator_id VARCHAR(64),                       -- User who created this provider
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(workspace_id, name)
);

CREATE INDEX idx_providers_workspace ON model_providers(workspace_id);
CREATE INDEX idx_providers_org ON model_providers(organization_id);
CREATE INDEX idx_providers_source ON model_providers(source);
CREATE INDEX idx_providers_type ON model_providers(provider_type);
CREATE INDEX idx_providers_creator ON model_providers(creator_id);
CREATE INDEX idx_providers_enabled ON model_providers(workspace_id, enabled) WHERE enabled = true;

-- ============================================================
-- API Keys
-- ============================================================
-- Note: endpoints table has been replaced by routes table (see routes.sql)
CREATE TABLE api_keys (
    id VARCHAR(32) PRIMARY KEY,
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    organization_id VARCHAR(64) NOT NULL,         -- Denormalized for efficient queries
    key_hash VARCHAR(64) NOT NULL UNIQUE,         -- SHA-256 hash of the key
    key_prefix VARCHAR(16) NOT NULL,              -- First 8 chars for identification (sk-air-xxxx)
    name VARCHAR(255),
    allowed_route_ids TEXT[],                     -- NULL = all routes in workspace
    -- Rate limits (override endpoint/route limits)
    rpm_limit INT,
    tpm_limit INT,
    rpd_limit INT,
    tpd_limit BIGINT,
    enabled BOOLEAN NOT NULL DEFAULT true,
    expires_at TIMESTAMPTZ,                       -- NULL = no expiration
    last_used_at TIMESTAMPTZ,
    metadata JSONB,
    -- Creator tracking
    creator_id VARCHAR(64) NOT NULL,              -- User who created this API key
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_api_keys_workspace ON api_keys(workspace_id);
CREATE INDEX idx_api_keys_org ON api_keys(organization_id);
CREATE INDEX idx_api_keys_hash ON api_keys(key_hash);
CREATE INDEX idx_api_keys_prefix ON api_keys(key_prefix);
CREATE INDEX idx_api_keys_creator ON api_keys(creator_id);
CREATE INDEX idx_api_keys_enabled ON api_keys(workspace_id, enabled) WHERE enabled = true;
