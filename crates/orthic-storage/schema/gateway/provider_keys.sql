-- Gateway: Provider Keys (Multi-Key Support for Providers)
-- Tables: provider_keys
--
-- Enables multiple API keys per provider for:
-- - Load balancing and rotation
-- - Failover and redundancy
-- - Per-key rate limits and cost tracking
--
-- This is the internal implementation of "Virtual Keys" -
-- users only see "Provider Keys" in the UI.

-- ============================================================
-- Provider Keys
-- ============================================================
CREATE TABLE IF NOT EXISTS provider_keys (
    id VARCHAR(32) PRIMARY KEY,                   -- pk_xxxx
    provider_id VARCHAR(32) NOT NULL REFERENCES model_providers(id) ON DELETE CASCADE,
    workspace_id VARCHAR(64) NOT NULL,            -- Denormalized for efficient queries
    organization_id VARCHAR(64) NOT NULL,         -- Denormalized for efficient queries

    -- Basic info
    name VARCHAR(255) NOT NULL,                   -- "Primary", "Backup", etc.
    description TEXT,

    -- Encrypted API key (AES-256-GCM)
    encrypted_key TEXT NOT NULL,                  -- Ciphertext (hex encoded)
    key_nonce VARCHAR(32) NOT NULL,               -- Nonce (base64 encoded)
    key_prefix VARCHAR(16),                       -- First few chars for identification (e.g., "sk-proj")

    -- Rotation/selection configuration
    enabled BOOLEAN NOT NULL DEFAULT true,
    weight INTEGER NOT NULL DEFAULT 100,          -- For weighted selection (0-1000)
    priority INTEGER NOT NULL DEFAULT 0,          -- For fallback selection (lower = higher priority)

    -- Per-key rate limits (optional, null = no limit)
    rate_limit_rpm INTEGER,                       -- Requests per minute
    rate_limit_tpm INTEGER,                       -- Tokens per minute
    rate_limit_rpd INTEGER,                       -- Requests per day
    rate_limit_tpd BIGINT,                        -- Tokens per day

    -- Cost tracking
    max_cost_usd DECIMAL(12,4),                   -- Monthly cost limit (null = no limit)
    current_cost_usd DECIMAL(12,4) NOT NULL DEFAULT 0, -- Current month's accumulated cost
    cost_reset_at TIMESTAMPTZ,                    -- When to reset current_cost_usd

    -- Health status (for automatic failover)
    health_status VARCHAR(20) NOT NULL DEFAULT 'healthy', -- healthy, degraded, unhealthy
    last_used_at TIMESTAMPTZ,
    last_error TEXT,
    error_count INTEGER NOT NULL DEFAULT 0,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,

    -- Audit
    creator_id VARCHAR(64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    rotated_at TIMESTAMPTZ,                       -- Last time key was rotated

    -- Constraints
    UNIQUE(provider_id, name)
);

-- Indexes for common queries
CREATE INDEX IF NOT EXISTS idx_provider_keys_provider ON provider_keys(provider_id);
CREATE INDEX IF NOT EXISTS idx_provider_keys_workspace ON provider_keys(workspace_id);
CREATE INDEX IF NOT EXISTS idx_provider_keys_org ON provider_keys(organization_id);
CREATE INDEX IF NOT EXISTS idx_provider_keys_enabled ON provider_keys(provider_id, enabled) WHERE enabled = true;
CREATE INDEX IF NOT EXISTS idx_provider_keys_health ON provider_keys(provider_id, health_status);
CREATE INDEX IF NOT EXISTS idx_provider_keys_priority ON provider_keys(provider_id, priority, weight);

-- ============================================================
-- Key Selection Mode for Providers
-- ============================================================
-- Add column to model_providers if not exists
-- This defines how to select among multiple keys

-- Handled by migrate tool: adds column if missing
-- ALTER TABLE model_providers ADD COLUMN IF NOT EXISTS key_selection_mode VARCHAR(20) DEFAULT 'weighted';
-- key_selection_mode values: weighted, round_robin, random, fallback, least_cost

-- ============================================================
-- Comments
-- ============================================================
COMMENT ON TABLE provider_keys IS 'Multiple API keys per provider for rotation, load balancing, and failover';
COMMENT ON COLUMN provider_keys.weight IS 'Selection weight for weighted/random modes (0-1000, higher = more likely)';
COMMENT ON COLUMN provider_keys.priority IS 'Priority for fallback mode (0 = highest priority, tried first)';
COMMENT ON COLUMN provider_keys.health_status IS 'Health status: healthy (OK), degraded (some errors), unhealthy (too many errors)';
COMMENT ON COLUMN provider_keys.consecutive_failures IS 'Number of consecutive failures, reset to 0 on success';
COMMENT ON COLUMN provider_keys.max_cost_usd IS 'Maximum monthly cost limit in USD, null means no limit';
