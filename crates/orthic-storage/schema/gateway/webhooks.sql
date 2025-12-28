-- Gateway: Webhooks
-- Tables: webhooks, webhook_deliveries

-- ============================================================
-- Webhooks
-- ============================================================
CREATE TABLE webhooks (
    id VARCHAR(32) PRIMARY KEY,              -- wh_xxx
    owner_id VARCHAR(64) NOT NULL,
    owner_type VARCHAR(32) NOT NULL,         -- user, organization
    name VARCHAR(255) NOT NULL,
    url TEXT NOT NULL,
    secret VARCHAR(255),                     -- For HMAC signature verification
    events TEXT[] NOT NULL,                  -- ['usage.recorded', 'quota.exceeded', 'api_key.created']
    enabled BOOLEAN NOT NULL DEFAULT true,
    retry_count INT NOT NULL DEFAULT 3,
    timeout_seconds INT NOT NULL DEFAULT 30,
    headers JSONB DEFAULT '{}',
    last_triggered_at TIMESTAMPTZ,
    last_success_at TIMESTAMPTZ,
    last_failure_at TIMESTAMPTZ,
    failure_count INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_webhooks_owner ON webhooks(owner_id);
CREATE INDEX idx_webhooks_enabled ON webhooks(enabled) WHERE enabled = true;

-- ============================================================
-- Webhook Deliveries (delivery history)
-- ============================================================
CREATE TABLE webhook_deliveries (
    id BIGSERIAL PRIMARY KEY,
    webhook_id VARCHAR(32) NOT NULL REFERENCES webhooks(id) ON DELETE CASCADE,
    event_type VARCHAR(64) NOT NULL,
    payload JSONB NOT NULL,
    attempt INT NOT NULL DEFAULT 1,
    status_code INT,
    response_body TEXT,
    response_time_ms INT,
    status VARCHAR(32) NOT NULL,             -- pending, success, failed, retrying
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    delivered_at TIMESTAMPTZ
);

CREATE INDEX idx_webhook_deliveries_webhook ON webhook_deliveries(webhook_id, created_at);
CREATE INDEX idx_webhook_deliveries_status ON webhook_deliveries(status) WHERE status != 'success';
