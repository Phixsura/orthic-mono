-- Synthetic Traffic Configuration
-- For metrics validation and testing without real LLM traffic

-- ID generator for synthetic tables
CREATE OR REPLACE FUNCTION gen_id(prefix TEXT)
RETURNS VARCHAR(32) AS $$
BEGIN
    RETURN prefix || '_' || encode(gen_random_bytes(12), 'hex');
END;
$$ LANGUAGE plpgsql;

-- Scenario templates (predefined test scenarios)
CREATE TABLE IF NOT EXISTS synthetic_scenarios (
    id VARCHAR(32) PRIMARY KEY DEFAULT gen_id('scn'),
    name VARCHAR(100) NOT NULL,
    description TEXT,

    -- Scenario type: 'success', 'error', 'slow', 'quota'
    scenario_type VARCHAR(20) NOT NULL,

    -- Scenario configuration (JSON)
    -- For success: {"latency_ms": [min, max], "tokens": [min, max]}
    -- For error: {"error_type": "rate_limit|auth|server_error|timeout", "status": 429}
    -- For quota: {"quota_type": "rpm|tpm|rpd|tpd"}
    config JSONB NOT NULL,

    -- System-defined scenarios cannot be deleted
    is_system BOOLEAN NOT NULL DEFAULT false,

    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Per-workspace synthetic traffic configuration
CREATE TABLE IF NOT EXISTS synthetic_traffic_config (
    id VARCHAR(32) PRIMARY KEY DEFAULT gen_id('stc'),
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,

    -- Control
    enabled BOOLEAN NOT NULL DEFAULT false,

    -- Traffic rate
    requests_per_minute INTEGER NOT NULL DEFAULT 10 CHECK (requests_per_minute >= 1 AND requests_per_minute <= 1000),

    -- Scenario configuration (JSON Array)
    -- [{"scenario_id": "scn_xxx", "weight": 0.5, "overrides": null}, ...]
    scenarios JSONB NOT NULL DEFAULT '[]',

    -- Which route and API key to use for synthetic requests
    route_id VARCHAR(32) REFERENCES routes(id) ON DELETE SET NULL,
    api_key_id VARCHAR(32) REFERENCES api_keys(id) ON DELETE SET NULL,

    -- Runtime state
    is_running BOOLEAN NOT NULL DEFAULT false,
    started_at TIMESTAMPTZ,
    stopped_at TIMESTAMPTZ,
    requests_sent BIGINT NOT NULL DEFAULT 0,

    -- Statistics (updated periodically)
    stats JSONB DEFAULT '{}',

    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),

    UNIQUE(workspace_id)
);

-- Indexes
CREATE INDEX IF NOT EXISTS idx_synthetic_config_workspace ON synthetic_traffic_config(workspace_id);
CREATE INDEX IF NOT EXISTS idx_synthetic_config_running ON synthetic_traffic_config(is_running) WHERE is_running = true;
CREATE INDEX IF NOT EXISTS idx_synthetic_scenarios_type ON synthetic_scenarios(scenario_type);

-- Insert system-defined scenarios
INSERT INTO synthetic_scenarios (id, name, description, scenario_type, config, is_system) VALUES
('scn_success_fast', 'Fast Success', 'Fast successful response (50-200ms, 100-500 tokens)', 'success',
 '{"latency_ms": [50, 200], "tokens": [100, 500]}', true),

('scn_success_normal', 'Normal Success', 'Normal successful response (200-800ms, 500-2000 tokens)', 'success',
 '{"latency_ms": [200, 800], "tokens": [500, 2000]}', true),

('scn_success_slow', 'Slow Success', 'Slow successful response (1-3s, 1000-4000 tokens)', 'success',
 '{"latency_ms": [1000, 3000], "tokens": [1000, 4000]}', true),

('scn_success_large', 'Large Response', 'Large token response (500-1000ms, 4000-8000 tokens)', 'success',
 '{"latency_ms": [500, 1000], "tokens": [4000, 8000]}', true),

('scn_error_ratelimit', 'Rate Limit Error', 'Provider rate limit error (429)', 'error',
 '{"error_type": "rate_limit", "status": 429, "message": "Rate limit exceeded"}', true),

('scn_error_auth', 'Auth Error', 'Authentication error (401)', 'error',
 '{"error_type": "auth", "status": 401, "message": "Invalid API key"}', true),

('scn_error_server', 'Server Error', 'Internal server error (500)', 'error',
 '{"error_type": "server_error", "status": 500, "message": "Internal server error"}', true),

('scn_error_timeout', 'Timeout Error', 'Request timeout', 'error',
 '{"error_type": "timeout", "timeout_ms": 30000, "message": "Request timed out"}', true),

('scn_error_unavailable', 'Service Unavailable', 'Service temporarily unavailable (503)', 'error',
 '{"error_type": "unavailable", "status": 503, "message": "Service temporarily unavailable"}', true),

('scn_quota_rpm', 'RPM Quota Exceeded', 'Requests per minute quota exceeded', 'quota',
 '{"quota_type": "rpm", "message": "RPM quota exceeded"}', true),

('scn_quota_tpm', 'TPM Quota Exceeded', 'Tokens per minute quota exceeded', 'quota',
 '{"quota_type": "tpm", "message": "TPM quota exceeded"}', true),

('scn_quota_rpd', 'RPD Quota Exceeded', 'Requests per day quota exceeded', 'quota',
 '{"quota_type": "rpd", "message": "RPD quota exceeded"}', true),

('scn_quota_tpd', 'TPD Quota Exceeded', 'Tokens per day quota exceeded', 'quota',
 '{"quota_type": "tpd", "message": "TPD quota exceeded"}', true)

ON CONFLICT (id) DO NOTHING;

-- Insert mock provider if not exists
INSERT INTO model_providers (id, name, provider_type, mode, base_url, source, enabled, metadata)
VALUES (
    'prv_mock_internal',
    'Mock Provider',
    'mock',
    'compatible',
    'internal://mock',
    'platform',
    true,
    '{
        "description": "Internal mock provider for synthetic traffic testing",
        "behavior": "configurable",
        "default_latency_ms": [100, 500],
        "default_tokens": [100, 2000]
    }'::jsonb
)
ON CONFLICT (id) DO NOTHING;
