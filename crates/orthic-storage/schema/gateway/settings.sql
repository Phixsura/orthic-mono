-- Gateway: Settings
-- Tables: settings_definitions, settings_values, settings_audit_log

-- ============================================================
-- Settings Definitions (metadata about settings)
-- ============================================================
CREATE TABLE settings_definitions (
    key VARCHAR(128) PRIMARY KEY,
    display_name VARCHAR(255) NOT NULL,
    description TEXT,
    category VARCHAR(64) NOT NULL,  -- general, security, quota, billing
    value_type VARCHAR(32) NOT NULL,  -- string, integer, boolean, json
    default_value TEXT,
    validation_regex TEXT,
    min_value BIGINT,
    max_value BIGINT,
    allowed_values TEXT[],
    is_sensitive BOOLEAN NOT NULL DEFAULT false,  -- mask in logs
    is_readonly BOOLEAN NOT NULL DEFAULT false,
    scope_levels TEXT[] NOT NULL DEFAULT '{"global"}',  -- global, organization, user
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_settings_def_category ON settings_definitions(category);

-- ============================================================
-- Settings Values (actual settings per scope)
-- ============================================================
CREATE TABLE settings_values (
    id VARCHAR(64) PRIMARY KEY,
    key VARCHAR(128) NOT NULL REFERENCES settings_definitions(key) ON DELETE CASCADE,
    scope_type VARCHAR(32) NOT NULL DEFAULT 'global',  -- global, organization, user
    scope_id VARCHAR(64),  -- org_id or user_id, NULL for global
    value TEXT NOT NULL,
    set_by VARCHAR(64),  -- user_id who set this
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(key, scope_type, scope_id)
);

CREATE INDEX idx_settings_val_key ON settings_values(key);
CREATE INDEX idx_settings_val_scope ON settings_values(scope_type, scope_id);

-- ============================================================
-- Settings Audit Log
-- ============================================================
CREATE TABLE settings_audit_log (
    id BIGSERIAL PRIMARY KEY,
    setting_id VARCHAR(64) NOT NULL,
    key VARCHAR(128) NOT NULL,
    scope_type VARCHAR(32) NOT NULL,
    scope_id VARCHAR(64),
    old_value TEXT,
    new_value TEXT,
    changed_by VARCHAR(64) NOT NULL,
    change_reason TEXT,
    ip_address VARCHAR(45),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_settings_audit_setting ON settings_audit_log(setting_id);
CREATE INDEX idx_settings_audit_key ON settings_audit_log(key, created_at);
CREATE INDEX idx_settings_audit_changed_by ON settings_audit_log(changed_by, created_at);
