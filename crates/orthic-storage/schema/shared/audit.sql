-- Shared: Audit Logs
-- Tables: audit_logs

-- ============================================================
-- Audit Logs (for gateway operations)
-- ============================================================
CREATE TABLE audit_logs (
    id BIGSERIAL PRIMARY KEY,
    actor_id VARCHAR(64) NOT NULL,           -- User or API Key ID
    actor_type VARCHAR(32) NOT NULL,         -- user, api_key, system
    actor_ip VARCHAR(45),                    -- IPv4 or IPv6
    organization_id VARCHAR(64),
    action VARCHAR(64) NOT NULL,             -- e.g., endpoint.create, api_key.delete
    resource_type VARCHAR(64) NOT NULL,      -- e.g., endpoint, api_key, provider
    resource_id VARCHAR(64),
    details JSONB,                           -- Action-specific details
    request_id VARCHAR(64),
    user_agent TEXT,
    status VARCHAR(32) NOT NULL,             -- success, failure
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_logs_created ON audit_logs(created_at);
CREATE INDEX idx_audit_logs_actor ON audit_logs(actor_id, created_at);
CREATE INDEX idx_audit_logs_org ON audit_logs(organization_id, created_at);
CREATE INDEX idx_audit_logs_action ON audit_logs(action, created_at);
CREATE INDEX idx_audit_logs_resource ON audit_logs(resource_type, resource_id);
