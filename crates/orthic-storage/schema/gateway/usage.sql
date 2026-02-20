-- Gateway: Usage Tracking
-- Tables: usage_records, usage_costs, byok_monthly_usage
--
-- Note: model_pricing table moved to model_pricing.sql with region support

-- ============================================================
-- Usage Records
-- ============================================================
CREATE TABLE usage_records (
    id BIGSERIAL PRIMARY KEY,
    api_key_id VARCHAR(32) NOT NULL,
    route_id VARCHAR(32) NOT NULL,
    provider_id VARCHAR(32) NOT NULL,
    workspace_id VARCHAR(64) NOT NULL,
    model VARCHAR(255) NOT NULL,
    input_tokens INT NOT NULL DEFAULT 0,
    output_tokens INT NOT NULL DEFAULT 0,
    total_tokens INT NOT NULL DEFAULT 0,
    -- Cache token support (Anthropic/Helicone style)
    cached_input_tokens INT DEFAULT 0,    -- tokens from provider cache (10% cost)
    cache_write_tokens INT DEFAULT 0,      -- tokens written to provider cache (125% cost)
    cache_hit BOOLEAN DEFAULT false,       -- response served from our gateway cache
    latency_ms INT,
    status VARCHAR(32) NOT NULL,
    error_code VARCHAR(64),
    provider_cost BIGINT DEFAULT 0,
    service_fee BIGINT DEFAULT 0,
    total_cost BIGINT DEFAULT 0,
    is_byok BOOLEAN DEFAULT false,
    is_synthetic BOOLEAN DEFAULT false,  -- true for synthetic/test traffic
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_usage_created ON usage_records(created_at);
CREATE INDEX idx_usage_workspace ON usage_records(workspace_id, created_at);
CREATE INDEX idx_usage_route ON usage_records(route_id, created_at);
CREATE INDEX idx_usage_api_key ON usage_records(api_key_id, created_at);

-- ============================================================
-- Usage Cost Records (computed from usage_records)
-- ============================================================
CREATE TABLE usage_costs (
    id BIGSERIAL PRIMARY KEY,
    usage_record_id BIGINT NOT NULL,
    workspace_id VARCHAR(64) NOT NULL,
    route_id VARCHAR(32) NOT NULL,
    provider_type VARCHAR(64) NOT NULL,
    model VARCHAR(255) NOT NULL,
    input_tokens INT NOT NULL,
    output_tokens INT NOT NULL,
    input_cost BIGINT NOT NULL,  -- microcents
    output_cost BIGINT NOT NULL,  -- microcents
    total_cost BIGINT NOT NULL,  -- microcents
    service_fee BIGINT NOT NULL DEFAULT 0,  -- for BYOK mode
    billing_mode VARCHAR(32) NOT NULL,  -- 'platform' or 'byok'
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_cost_workspace ON usage_costs(workspace_id, created_at);
CREATE INDEX idx_cost_route ON usage_costs(route_id, created_at);

-- ============================================================
-- BYOK Monthly Usage Tracking
-- ============================================================
CREATE TABLE byok_monthly_usage (
    workspace_id VARCHAR(64) NOT NULL,
    month DATE NOT NULL,
    request_count BIGINT NOT NULL DEFAULT 0,
    free_limit BIGINT NOT NULL DEFAULT 1000000,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (workspace_id, month)
);

CREATE INDEX idx_byok_workspace ON byok_monthly_usage(workspace_id);
