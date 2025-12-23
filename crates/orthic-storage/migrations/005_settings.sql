-- Settings Configuration Tables
-- Database-driven settings with 2-layer scope hierarchy (Global → Tenant)

-- ============================================================
-- 1. Settings Definitions Table
-- ============================================================
-- Stores metadata about each configurable setting

CREATE TABLE IF NOT EXISTS settings_definitions (
    id              SERIAL PRIMARY KEY,

    -- Unique key (e.g., "pii.action", "quota.rpm_default")
    key             VARCHAR(128) NOT NULL UNIQUE,

    -- Display metadata
    display_name    VARCHAR(256) NOT NULL,
    description     TEXT,
    category        VARCHAR(64) NOT NULL,        -- security, quota, billing, audit

    -- Type definition
    value_type      VARCHAR(32) NOT NULL,        -- string, int, float, bool, json, enum
    default_value   JSONB NOT NULL,              -- Default value (JSONB for flexibility)

    -- Validation rules
    validation      JSONB,                        -- JSON Schema or simple constraints
    enum_values     TEXT[],                       -- Allowed values for enum type

    -- Scope control
    allowed_scopes  TEXT[] NOT NULL DEFAULT '{global}',  -- Which scopes can override

    -- Flags
    is_sensitive    BOOLEAN NOT NULL DEFAULT FALSE,      -- Mask in logs/API
    is_readonly     BOOLEAN NOT NULL DEFAULT FALSE,      -- Cannot be changed via API
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,       -- Active or deprecated

    -- Timestamps
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes for definitions
CREATE INDEX IF NOT EXISTS idx_settings_def_category
    ON settings_definitions(category);
CREATE INDEX IF NOT EXISTS idx_settings_def_enabled
    ON settings_definitions(is_enabled) WHERE is_enabled = TRUE;

-- ============================================================
-- 2. Settings Values Table
-- ============================================================
-- Stores actual configuration values with scope-based overrides

CREATE TABLE IF NOT EXISTS settings_values (
    id              SERIAL PRIMARY KEY,

    -- Reference to definition
    setting_key     VARCHAR(128) NOT NULL REFERENCES settings_definitions(key) ON DELETE CASCADE,

    -- Scope (determines override level)
    scope           VARCHAR(32) NOT NULL,         -- global, tenant
    scope_id        VARCHAR(128),                 -- tenant_id (NULL for global)

    -- Value
    value           JSONB NOT NULL,

    -- Versioning for optimistic locking
    version         INT NOT NULL DEFAULT 1,

    -- Audit fields
    created_by      VARCHAR(128),
    updated_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- Unique constraint: one value per key per scope
    CONSTRAINT uq_settings_values_key_scope
        UNIQUE NULLS NOT DISTINCT (setting_key, scope, scope_id)
);

-- Indexes for values
CREATE INDEX IF NOT EXISTS idx_settings_val_key
    ON settings_values(setting_key);
CREATE INDEX IF NOT EXISTS idx_settings_val_scope
    ON settings_values(scope, scope_id);
CREATE INDEX IF NOT EXISTS idx_settings_val_updated
    ON settings_values(updated_at);

-- ============================================================
-- 3. Settings Audit Log Table
-- ============================================================
-- Records all configuration changes for compliance and debugging

CREATE TABLE IF NOT EXISTS settings_audit_log (
    id              BIGSERIAL PRIMARY KEY,

    -- What changed
    setting_key     VARCHAR(128) NOT NULL,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    -- Change details
    action          VARCHAR(16) NOT NULL,         -- created, updated, deleted
    old_value       JSONB,
    new_value       JSONB,

    -- Who made the change
    actor_id        VARCHAR(128),
    actor_type      VARCHAR(32) DEFAULT 'user',   -- user, system, api

    -- Request context
    source_ip       INET,
    user_agent      TEXT,
    request_id      VARCHAR(64),

    -- Timestamp
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes for audit log
CREATE INDEX IF NOT EXISTS idx_settings_audit_key
    ON settings_audit_log(setting_key);
CREATE INDEX IF NOT EXISTS idx_settings_audit_time
    ON settings_audit_log(created_at);
CREATE INDEX IF NOT EXISTS idx_settings_audit_actor
    ON settings_audit_log(actor_id);
CREATE INDEX IF NOT EXISTS idx_settings_audit_scope
    ON settings_audit_log(scope, scope_id);

-- ============================================================
-- 4. Updated At Trigger
-- ============================================================

-- Trigger function to auto-update updated_at
CREATE OR REPLACE FUNCTION settings_update_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Apply trigger to definitions
DROP TRIGGER IF EXISTS settings_definitions_updated_at ON settings_definitions;
CREATE TRIGGER settings_definitions_updated_at
    BEFORE UPDATE ON settings_definitions
    FOR EACH ROW
    EXECUTE FUNCTION settings_update_updated_at();

-- Apply trigger to values
DROP TRIGGER IF EXISTS settings_values_updated_at ON settings_values;
CREATE TRIGGER settings_values_updated_at
    BEFORE UPDATE ON settings_values
    FOR EACH ROW
    EXECUTE FUNCTION settings_update_updated_at();

-- ============================================================
-- 5. PostgreSQL NOTIFY Trigger for Hot-Reload
-- ============================================================

CREATE OR REPLACE FUNCTION settings_notify_change()
RETURNS TRIGGER AS $$
BEGIN
    PERFORM pg_notify('settings_changed', json_build_object(
        'key', COALESCE(NEW.setting_key, OLD.setting_key),
        'scope', COALESCE(NEW.scope, OLD.scope),
        'scope_id', COALESCE(NEW.scope_id, OLD.scope_id),
        'action', TG_OP
    )::text);
    RETURN COALESCE(NEW, OLD);
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS settings_values_notify ON settings_values;
CREATE TRIGGER settings_values_notify
    AFTER INSERT OR UPDATE OR DELETE ON settings_values
    FOR EACH ROW
    EXECUTE FUNCTION settings_notify_change();

-- ============================================================
-- 6. Built-in Setting Definitions
-- ============================================================

INSERT INTO settings_definitions (key, display_name, description, category, value_type, default_value, enum_values, allowed_scopes, is_sensitive, is_readonly) VALUES

-- Security settings
('pii.action', 'PII Detection Action', 'Action to take when PII is detected in requests', 'security', 'enum', '"log_only"',
 ARRAY['disabled', 'log_only', 'block', 'mask'], ARRAY['global', 'tenant'], FALSE, FALSE),

('pii.categories_enabled', 'PII Categories', 'Categories of PII to detect', 'security', 'json', '["*"]',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('filter.injection_action', 'Injection Detection', 'Action for SQL/command injection attempts', 'security', 'enum', '"block"',
 ARRAY['disabled', 'log_only', 'block'], ARRAY['global', 'tenant'], FALSE, FALSE),

('filter.sensitive_action', 'Sensitive Words', 'Action for sensitive word detection', 'security', 'enum', '"disabled"',
 ARRAY['disabled', 'log_only', 'block'], ARRAY['global', 'tenant'], FALSE, FALSE),

-- Quota settings
('quota.rpm_default', 'Default RPM', 'Default requests per minute limit', 'quota', 'int', '60',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('quota.tpm_default', 'Default TPM', 'Default tokens per minute limit', 'quota', 'int', '100000',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('quota.rpd_default', 'Default RPD', 'Default requests per day limit', 'quota', 'int', '10000',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('quota.daily_limit_enabled', 'Enable Daily Limits', 'Whether to enforce daily quota limits', 'quota', 'bool', 'false',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('quota.algorithm', 'Rate Limit Algorithm', 'Rate limiting algorithm to use', 'quota', 'enum', '"token_bucket"',
 ARRAY['token_bucket', 'sliding_window', 'fixed_window'], ARRAY['global'], FALSE, FALSE),

-- Billing settings
('billing.enabled', 'Enable Billing', 'Whether to track usage for billing', 'billing', 'bool', 'true',
 NULL, ARRAY['global'], FALSE, FALSE),

('billing.currency', 'Currency', 'Billing currency code', 'billing', 'string', '"USD"',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('billing.markup_rate', 'Markup Rate', 'Price markup multiplier', 'billing', 'float', '1.0',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

-- Audit settings
('audit.log_requests', 'Log Requests', 'Whether to log all API requests', 'audit', 'bool', 'true',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('audit.log_retention_days', 'Log Retention', 'Days to retain audit logs', 'audit', 'int', '7',
 NULL, ARRAY['global'], FALSE, FALSE),

('audit.mask_sensitive', 'Mask Sensitive Data', 'Whether to mask sensitive data in logs', 'audit', 'bool', 'true',
 NULL, ARRAY['global'], FALSE, FALSE),

('audit.include_request_body', 'Log Request Body', 'Whether to include request body in logs', 'audit', 'bool', 'false',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE),

('audit.include_response_body', 'Log Response Body', 'Whether to include response body in logs', 'audit', 'bool', 'false',
 NULL, ARRAY['global', 'tenant'], FALSE, FALSE)

ON CONFLICT (key) DO NOTHING;

-- ============================================================
-- 7. Comments
-- ============================================================

COMMENT ON TABLE settings_definitions IS 'Configuration item metadata and defaults';
COMMENT ON TABLE settings_values IS 'Actual configuration values with scope-based overrides';
COMMENT ON TABLE settings_audit_log IS 'Audit trail of all configuration changes';

COMMENT ON COLUMN settings_definitions.key IS 'Unique identifier like "category.subcategory.name"';
COMMENT ON COLUMN settings_definitions.allowed_scopes IS 'Which scope levels can override this setting';
COMMENT ON COLUMN settings_values.scope IS 'Scope type: global or tenant';
COMMENT ON COLUMN settings_values.scope_id IS 'Scope identifier (tenant_id for tenant scope, NULL for global)';
