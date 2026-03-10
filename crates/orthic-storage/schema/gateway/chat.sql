-- Gateway: Chat Logs
-- Tables: chat_logs
-- High-frequency LLM chat API logs with optimized query indexes
-- Retention: 7 days (configurable)

-- ============================================================
-- Chat Logs
-- ============================================================
CREATE TABLE chat_logs (
    id              BIGSERIAL PRIMARY KEY,
    logid           VARCHAR(34) NOT NULL UNIQUE,  -- Request tracing ID (34-char unique ID)

    -- Identity information
    api_key_id      VARCHAR(32),
    workspace_id    VARCHAR(64),          -- Workspace this request belongs to
    organization_id VARCHAR(64),

    -- Request information
    model           VARCHAR(128),
    provider        VARCHAR(64),
    provider_id     VARCHAR(32),          -- Provider ID for joins
    is_streaming    BOOLEAN DEFAULT FALSE,
    route_id        VARCHAR(64),

    -- Request/Response content
    prompt_content  TEXT,                 -- Full prompt/messages content
    response_content TEXT,                -- Full response content

    -- Tool usage
    tools_used      JSONB,                -- [{name, arguments, result}]

    -- Fallback information
    fallback_used   BOOLEAN DEFAULT FALSE,
    fallback_from_route_id VARCHAR(64), -- Original route if fallback triggered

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

    -- Custom metadata (X-Orthic-Meta-* headers)
    metadata        JSONB,        -- {"key": "value", "_user": "user123"}

    -- Trace context
    trace_id        VARCHAR(64),
    span_id         VARCHAR(64),
    parent_span_id  VARCHAR(64),
    session_id      VARCHAR(64),
    response_id     VARCHAR(128),
    previous_response_id VARCHAR(128),

    -- Chain hash for tamper-evident audit trail
    chain_hash      VARCHAR(128),
    previous_hash   VARCHAR(128),

    -- Timestamps
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Primary query index: time-based queries (most common)
CREATE INDEX idx_chat_logs_created_at ON chat_logs (created_at DESC);

-- Filter indexes: common query patterns
CREATE INDEX idx_chat_logs_api_key_id ON chat_logs (api_key_id, created_at DESC) WHERE api_key_id IS NOT NULL;
CREATE INDEX idx_chat_logs_org_id ON chat_logs (organization_id, created_at DESC) WHERE organization_id IS NOT NULL;
CREATE INDEX idx_chat_logs_workspace_id ON chat_logs (workspace_id, created_at DESC) WHERE workspace_id IS NOT NULL;
CREATE INDEX idx_chat_logs_model ON chat_logs (model, created_at DESC) WHERE model IS NOT NULL;
CREATE INDEX idx_chat_logs_status ON chat_logs (status, created_at DESC);
CREATE INDEX idx_chat_logs_risk_level ON chat_logs (risk_level, created_at DESC) WHERE risk_level IS NOT NULL;

-- Route index
CREATE INDEX idx_chat_logs_route_id ON chat_logs (route_id, created_at DESC) WHERE route_id IS NOT NULL;

-- Metadata query index (GIN for JSONB queries)
CREATE INDEX idx_chat_logs_metadata ON chat_logs USING GIN (metadata) WHERE metadata IS NOT NULL;

-- User attribution index (from metadata._user)
CREATE INDEX idx_chat_logs_metadata_user ON chat_logs ((metadata->>'_user'), created_at DESC) WHERE metadata->>'_user' IS NOT NULL;

-- Comment for documentation
COMMENT ON TABLE chat_logs IS 'High-frequency LLM chat API logs. Separate from audit_logs for performance. 7-day retention.';
COMMENT ON COLUMN chat_logs.logid IS 'Unique request tracing ID (34 chars), format: timestamp(14)+ip(12)+millis(3)+counter(3)+random(2)';
COMMENT ON COLUMN chat_logs.cost_microcents IS 'Cost in microcents (1/1000000 USD). 1000000 = $1.00';
COMMENT ON COLUMN chat_logs.ttft_ms IS 'Time to first token in milliseconds. Only for streaming requests.';
COMMENT ON COLUMN chat_logs.risk_types IS 'Array of detected risk types: pii_detected, injection_detected, secret_detected, etc.';
COMMENT ON COLUMN chat_logs.prompt_content IS 'Full prompt/messages JSON content';
COMMENT ON COLUMN chat_logs.response_content IS 'Full response content or choices';
COMMENT ON COLUMN chat_logs.tools_used IS 'Array of tool/function calls: [{name, arguments, result}]';
COMMENT ON COLUMN chat_logs.fallback_used IS 'Whether fallback to another endpoint was triggered';
COMMENT ON COLUMN chat_logs.metadata IS 'Custom metadata from X-Orthic-Meta-* headers. Special key _user for user attribution.';