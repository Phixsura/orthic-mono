-- Gateway: Alert Rules and Alert History
-- Tables: alert_rules, alert_history

-- ============================================================
-- Alert Rules
-- ============================================================
CREATE TABLE alert_rules (
    id VARCHAR(36) PRIMARY KEY DEFAULT gen_random_uuid()::TEXT,
    workspace_id VARCHAR(64) NOT NULL,
    organization_id VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    metric VARCHAR(128) NOT NULL,
    condition VARCHAR(16) NOT NULL,
    threshold DOUBLE PRECISION NOT NULL,
    period VARCHAR(16) NOT NULL DEFAULT '5m',
    webhook_url TEXT,
    channels TEXT[] NOT NULL DEFAULT '{}',
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    last_triggered_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_alert_rules_workspace ON alert_rules(workspace_id);
CREATE INDEX idx_alert_rules_enabled ON alert_rules(workspace_id) WHERE enabled = TRUE;

-- ============================================================
-- Alert History
-- ============================================================
CREATE TABLE alert_history (
    id VARCHAR(36) PRIMARY KEY DEFAULT gen_random_uuid()::TEXT,
    workspace_id VARCHAR(64) NOT NULL,
    rule_id VARCHAR(36) NOT NULL REFERENCES alert_rules(id) ON DELETE CASCADE,
    rule_name VARCHAR(255) NOT NULL,
    metric VARCHAR(128) NOT NULL,
    value DOUBLE PRECISION NOT NULL,
    threshold DOUBLE PRECISION NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'triggered',
    triggered_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    resolved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_alert_history_workspace ON alert_history(workspace_id, triggered_at DESC);
CREATE INDEX idx_alert_history_rule ON alert_history(rule_id);
CREATE INDEX idx_alert_history_status ON alert_history(status);
