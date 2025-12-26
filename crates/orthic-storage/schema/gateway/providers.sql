-- Gateway: Model Providers, Endpoints, API Keys
-- Tables: model_providers, endpoints, api_keys

-- ============================================================
-- Model Providers
-- ============================================================
CREATE TABLE model_providers (
    id VARCHAR(32) PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    provider_type VARCHAR(64) NOT NULL,
    mode VARCHAR(32) NOT NULL DEFAULT 'compatible',
    base_url TEXT NOT NULL,
    api_key TEXT,
    api_key_encrypted TEXT,
    api_key_nonce TEXT,
    source VARCHAR(32) NOT NULL DEFAULT 'byok',
    owner_id VARCHAR(64),
    owner_type VARCHAR(32) NOT NULL DEFAULT 'user',
    organization_id VARCHAR(64),
    enabled BOOLEAN NOT NULL DEFAULT true,
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_providers_owner ON model_providers(owner_id) WHERE owner_id IS NOT NULL;
CREATE INDEX idx_providers_source ON model_providers(source);
CREATE INDEX idx_providers_type ON model_providers(provider_type);
CREATE INDEX idx_providers_org ON model_providers(organization_id) WHERE organization_id IS NOT NULL;

-- ============================================================
-- Endpoints
-- ============================================================
CREATE TABLE endpoints (
    id VARCHAR(32) PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    model VARCHAR(255) NOT NULL,
    provider_id VARCHAR(32) NOT NULL REFERENCES model_providers(id) ON DELETE CASCADE,
    owner_id VARCHAR(64) NOT NULL,
    owner_type VARCHAR(32) NOT NULL DEFAULT 'user',
    organization_id VARCHAR(64),
    rpm_limit INT,
    tpm_limit INT,
    rpd_limit INT,
    tpd_limit BIGINT,
    tpm_limit_monthly BIGINT,
    rpm_limit_monthly INT,
    fallback_endpoint_id VARCHAR(32) REFERENCES endpoints(id) ON DELETE SET NULL,
    pii_action VARCHAR(32) DEFAULT 'mask',
    enabled BOOLEAN NOT NULL DEFAULT true,
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(owner_id, name)
);

CREATE INDEX idx_endpoints_owner ON endpoints(owner_id);
CREATE INDEX idx_endpoints_provider ON endpoints(provider_id);
CREATE INDEX idx_endpoints_model ON endpoints(model);
CREATE INDEX idx_endpoints_org ON endpoints(organization_id) WHERE organization_id IS NOT NULL;

-- ============================================================
-- API Keys
-- ============================================================
CREATE TABLE api_keys (
    id VARCHAR(32) PRIMARY KEY,
    key_hash VARCHAR(64) NOT NULL UNIQUE,
    key_prefix VARCHAR(16) NOT NULL,
    name VARCHAR(255),
    owner_id VARCHAR(64) NOT NULL,
    owner_type VARCHAR(32) NOT NULL DEFAULT 'user',
    organization_id VARCHAR(64),
    allowed_endpoint_ids TEXT[],
    rpm_limit INT,
    tpm_limit INT,
    rpd_limit INT,
    tpd_limit BIGINT,
    enabled BOOLEAN NOT NULL DEFAULT true,
    expires_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_api_keys_hash ON api_keys(key_hash);
CREATE INDEX idx_api_keys_owner ON api_keys(owner_id);
CREATE INDEX idx_api_keys_enabled ON api_keys(enabled) WHERE enabled = true;
CREATE INDEX idx_api_keys_org ON api_keys(organization_id) WHERE organization_id IS NOT NULL;
