-- Gateway: Model Pricing
-- Stores LLM model pricing data with versioning and sync tracking
--
-- Data Sources:
-- 1. External API sync (LiteLLM, provider APIs)
-- 2. Manual Console entry
-- 3. Static JSON files (fallback)
--
-- Pricing is stored in internal units:
-- - USD: microcents (1/1,000,000 of dollar)
-- - CNY: 微分 (1/1,000,000 of yuan)
-- Both use the same precision for consistency.

-- ============================================================
-- Model Pricing
-- ============================================================
CREATE TABLE model_pricing (
    id VARCHAR(32) PRIMARY KEY,

    -- Model identification
    provider_type VARCHAR(64) NOT NULL,           -- openai, anthropic, deepseek, zhipu, etc.
    model_id VARCHAR(255) NOT NULL,               -- gpt-4o, claude-3-sonnet, deepseek-chat
    display_name VARCHAR(255),                    -- Human-readable name

    -- Region and currency
    region VARCHAR(8) NOT NULL DEFAULT 'us',      -- us, cn, eu
    currency VARCHAR(8) NOT NULL DEFAULT 'USD',   -- USD, CNY, EUR

    -- Pricing (per 1M tokens, in internal units: microcents/微分)
    input_price_per_million BIGINT NOT NULL,      -- Input token price
    output_price_per_million BIGINT NOT NULL,     -- Output token price
    cache_read_price_per_million BIGINT,          -- Cached input price (if supported)
    cache_write_price_per_million BIGINT,         -- Cache write price (if supported)

    -- Model capabilities
    context_window INT,                           -- Max context length
    max_output_tokens INT,                        -- Max output tokens
    supports_vision BOOLEAN DEFAULT false,
    supports_function_calling BOOLEAN DEFAULT true,
    supports_streaming BOOLEAN DEFAULT true,

    -- Data source tracking
    source VARCHAR(32) NOT NULL DEFAULT 'manual', -- manual, litellm, provider_api, static_file
    source_url TEXT,                              -- URL of the source (for sync tracking)
    source_version VARCHAR(64),                   -- Version/hash from source

    -- Status
    enabled BOOLEAN NOT NULL DEFAULT true,
    deprecated BOOLEAN NOT NULL DEFAULT false,
    deprecated_at TIMESTAMPTZ,
    replacement_model_id VARCHAR(255),            -- Suggested replacement if deprecated

    -- Timestamps
    effective_from TIMESTAMPTZ NOT NULL DEFAULT NOW(),  -- When this price becomes effective
    effective_until TIMESTAMPTZ,                        -- NULL = currently effective
    synced_at TIMESTAMPTZ,                              -- Last sync from external source
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- Unique constraint: one active price per model per region
    UNIQUE(provider_type, model_id, region, effective_from)
);

-- Index for querying current pricing
CREATE INDEX idx_model_pricing_lookup ON model_pricing(provider_type, model_id, region)
    WHERE enabled = true AND (effective_until IS NULL OR effective_until > NOW());

-- Index for provider listing
CREATE INDEX idx_model_pricing_provider ON model_pricing(provider_type, region)
    WHERE enabled = true;

-- Index for sync tracking
CREATE INDEX idx_model_pricing_sync ON model_pricing(source, synced_at);

-- Index for deprecated models
CREATE INDEX idx_model_pricing_deprecated ON model_pricing(deprecated, deprecated_at)
    WHERE deprecated = true;

-- ============================================================
-- Pricing Sync History
-- ============================================================
-- Tracks sync operations for audit and debugging
CREATE TABLE pricing_sync_history (
    id BIGSERIAL PRIMARY KEY,

    source VARCHAR(32) NOT NULL,                  -- litellm, provider_api, manual
    source_url TEXT,
    region VARCHAR(8) NOT NULL,

    -- Sync results
    status VARCHAR(32) NOT NULL,                  -- success, partial, failed
    models_total INT NOT NULL DEFAULT 0,          -- Total models in source
    models_added INT NOT NULL DEFAULT 0,          -- New models added
    models_updated INT NOT NULL DEFAULT 0,        -- Existing models updated
    models_unchanged INT NOT NULL DEFAULT 0,      -- No changes needed
    models_deprecated INT NOT NULL DEFAULT 0,     -- Models marked deprecated

    -- Error tracking
    error_message TEXT,
    errors JSONB,                                 -- [{model_id, error}]

    -- Timestamps
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    duration_ms INT GENERATED ALWAYS AS (
        EXTRACT(EPOCH FROM (completed_at - started_at)) * 1000
    ) STORED
);

CREATE INDEX idx_pricing_sync_history_source ON pricing_sync_history(source, started_at DESC);
CREATE INDEX idx_pricing_sync_history_region ON pricing_sync_history(region, started_at DESC);

-- ============================================================
-- Comments
-- ============================================================
COMMENT ON TABLE model_pricing IS 'LLM model pricing with versioning. Prices in microcents (USD) or 微分 (CNY).';
COMMENT ON COLUMN model_pricing.input_price_per_million IS 'Input token price per 1M tokens in internal units (microcents/微分)';
COMMENT ON COLUMN model_pricing.output_price_per_million IS 'Output token price per 1M tokens in internal units';
COMMENT ON COLUMN model_pricing.source IS 'Data source: manual (Console), litellm (LiteLLM API), provider_api, static_file';
COMMENT ON COLUMN model_pricing.effective_from IS 'When this pricing becomes effective. Allows scheduling future price changes.';
COMMENT ON COLUMN model_pricing.effective_until IS 'When this pricing expires. NULL means currently active.';

COMMENT ON TABLE pricing_sync_history IS 'Audit log of pricing sync operations from external sources.';
