-- Gateway: Chat Logs
-- Tables: chat_logs
-- High-frequency LLM chat API logs with optimized query indexes
-- Retention: 7 days (configurable)

-- ============================================================
-- Chat Logs
-- ============================================================
CREATE TABLE chat_logs (
    id              BIGSERIAL PRIMARY KEY,
    request_id      VARCHAR(64) NOT NULL,

    -- Identity information
    api_key_id      VARCHAR(32),
    organization_id VARCHAR(32),
    team_id         VARCHAR(32),

    -- Request information
    model           VARCHAR(128),
    provider        VARCHAR(64),
    endpoint_id     VARCHAR(32),
    is_streaming    BOOLEAN DEFAULT FALSE,

    -- Token statistics
    tokens_in       INTEGER,
    tokens_out      INTEGER,
    tokens_total    INTEGER GENERATED ALWAYS AS (COALESCE(tokens_in, 0) + COALESCE(tokens_out, 0)) STORED,

    -- Cost information (in microcents: 1/1000000 of a dollar)
    cost_microcents BIGINT,

    -- Performance information
    latency_ms      INTEGER,
    ttft_ms         INTEGER,  -- Time to first token (streaming)

    -- Status
    status          VARCHAR(32) NOT NULL,  -- success, error, rate_limited, quota_exceeded, blocked
    status_code     SMALLINT,
    error_message   TEXT,

    -- Risk information
    risk_level      VARCHAR(16),  -- none, low, medium, high, critical
    risk_types      TEXT[],       -- pii_detected, injection_detected, etc.

    -- Timestamps
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- Constraints
    CONSTRAINT chat_logs_request_id_key UNIQUE (request_id)
);

-- Primary query index: time-based queries (most common)
CREATE INDEX idx_chat_logs_created_at ON chat_logs (created_at DESC);

-- Filter indexes: common query patterns
CREATE INDEX idx_chat_logs_api_key_id ON chat_logs (api_key_id, created_at DESC) WHERE api_key_id IS NOT NULL;
CREATE INDEX idx_chat_logs_org_id ON chat_logs (organization_id, created_at DESC) WHERE organization_id IS NOT NULL;
CREATE INDEX idx_chat_logs_model ON chat_logs (model, created_at DESC) WHERE model IS NOT NULL;
CREATE INDEX idx_chat_logs_status ON chat_logs (status, created_at DESC);
CREATE INDEX idx_chat_logs_risk_level ON chat_logs (risk_level, created_at DESC) WHERE risk_level IS NOT NULL;

-- Comment for documentation
COMMENT ON TABLE chat_logs IS 'High-frequency LLM chat API logs. Separate from audit_logs for performance. 7-day retention.';
COMMENT ON COLUMN chat_logs.cost_microcents IS 'Cost in microcents (1/1000000 USD). 1000000 = $1.00';
COMMENT ON COLUMN chat_logs.ttft_ms IS 'Time to first token in milliseconds. Only for streaming requests.';
COMMENT ON COLUMN chat_logs.risk_types IS 'Array of detected risk types: pii_detected, injection_detected, secret_detected, etc.';
