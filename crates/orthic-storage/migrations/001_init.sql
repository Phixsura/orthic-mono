-- Orthic Storage Schema
-- Complete database schema for Airlock LLM Gateway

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
    source VARCHAR(32) NOT NULL DEFAULT 'byok',
    owner_id VARCHAR(64),
    owner_type VARCHAR(32) NOT NULL DEFAULT 'user',
    organization_id VARCHAR(32),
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
    organization_id VARCHAR(32),
    rpm_limit INT,
    tpm_limit INT,
    rpd_limit INT,
    tpd_limit BIGINT,
    tpm_limit_monthly BIGINT,
    rpm_limit_monthly INT,
    fallback_endpoint_id VARCHAR(32) REFERENCES endpoints(id) ON DELETE SET NULL,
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
    organization_id VARCHAR(32),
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

-- ============================================================
-- Usage Records
-- ============================================================
CREATE TABLE usage_records (
    id BIGSERIAL PRIMARY KEY,
    api_key_id VARCHAR(32) NOT NULL,
    endpoint_id VARCHAR(32) NOT NULL,
    provider_id VARCHAR(32) NOT NULL,
    owner_id VARCHAR(64) NOT NULL,
    model VARCHAR(255) NOT NULL,
    input_tokens INT NOT NULL DEFAULT 0,
    output_tokens INT NOT NULL DEFAULT 0,
    total_tokens INT NOT NULL DEFAULT 0,
    latency_ms INT,
    status VARCHAR(32) NOT NULL,
    error_code VARCHAR(64),
    provider_cost BIGINT DEFAULT 0,
    service_fee BIGINT DEFAULT 0,
    total_cost BIGINT DEFAULT 0,
    is_byok BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_usage_created ON usage_records(created_at);
CREATE INDEX idx_usage_owner ON usage_records(owner_id, created_at);
CREATE INDEX idx_usage_endpoint ON usage_records(endpoint_id, created_at);
CREATE INDEX idx_usage_api_key ON usage_records(api_key_id, created_at);

-- ============================================================
-- Model Pricing (per million tokens)
-- ============================================================
CREATE TABLE model_pricing (
    id VARCHAR(32) PRIMARY KEY,
    provider_type VARCHAR(64) NOT NULL,
    model_pattern VARCHAR(255) NOT NULL,
    input_price_per_million BIGINT NOT NULL,  -- in microcents (1/1000000 of a dollar)
    output_price_per_million BIGINT NOT NULL,
    effective_from TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    effective_to TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_pricing_provider ON model_pricing(provider_type);
CREATE INDEX idx_pricing_model ON model_pricing(model_pattern);
CREATE INDEX idx_pricing_effective ON model_pricing(effective_from, effective_to);

-- ============================================================
-- Credit Accounts
-- ============================================================
CREATE TABLE credit_accounts (
    id VARCHAR(32) PRIMARY KEY,
    owner_id VARCHAR(64) NOT NULL UNIQUE,
    balance BIGINT NOT NULL DEFAULT 0,  -- in microcents
    currency VARCHAR(3) NOT NULL DEFAULT 'USD',
    credit_limit BIGINT DEFAULT 0,  -- negative balance allowed up to this
    status VARCHAR(32) NOT NULL DEFAULT 'active',
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_credit_owner ON credit_accounts(owner_id);
CREATE INDEX idx_credit_status ON credit_accounts(status);
CREATE INDEX idx_credit_balance ON credit_accounts(balance) WHERE status = 'active';

-- ============================================================
-- Credit Transactions
-- ============================================================
CREATE TABLE credit_transactions (
    id BIGSERIAL PRIMARY KEY,
    account_id VARCHAR(32) NOT NULL REFERENCES credit_accounts(id),
    type VARCHAR(32) NOT NULL,  -- 'topup', 'usage', 'refund', 'adjustment'
    amount BIGINT NOT NULL,  -- positive for credit, negative for debit
    balance_after BIGINT NOT NULL,
    reference_id VARCHAR(64),  -- usage_record_id or payment_id
    description TEXT,
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_txn_account ON credit_transactions(account_id, created_at);
CREATE INDEX idx_txn_type ON credit_transactions(type, created_at);
CREATE INDEX idx_txn_reference ON credit_transactions(reference_id);

-- ============================================================
-- Usage Cost Records (computed from usage_records)
-- ============================================================
CREATE TABLE usage_costs (
    id BIGSERIAL PRIMARY KEY,
    usage_record_id BIGINT NOT NULL,
    owner_id VARCHAR(64) NOT NULL,
    endpoint_id VARCHAR(32) NOT NULL,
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

CREATE INDEX idx_cost_owner ON usage_costs(owner_id, created_at);
CREATE INDEX idx_cost_endpoint ON usage_costs(endpoint_id, created_at);

-- ============================================================
-- BYOK Monthly Usage Tracking
-- ============================================================
CREATE TABLE byok_monthly_usage (
    owner_id VARCHAR(64) NOT NULL,
    month DATE NOT NULL,
    request_count BIGINT NOT NULL DEFAULT 0,
    free_limit BIGINT NOT NULL DEFAULT 1000000,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (owner_id, month)
);

CREATE INDEX idx_byok_owner ON byok_monthly_usage(owner_id);

-- ============================================================
-- Organizations (multi-tenancy)
-- ============================================================
CREATE TABLE organizations (
    id VARCHAR(32) PRIMARY KEY,              -- org_xxx
    name VARCHAR(255) NOT NULL,
    slug VARCHAR(64) NOT NULL UNIQUE,        -- URL-friendly identifier
    owner_user_id VARCHAR(64) NOT NULL,      -- Organization owner
    settings JSONB DEFAULT '{}',
    max_members INT DEFAULT 100,
    max_endpoints INT DEFAULT 50,
    max_api_keys INT DEFAULT 100,
    status VARCHAR(32) NOT NULL DEFAULT 'active',  -- active, suspended, deleted
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_organizations_slug ON organizations(slug);
CREATE INDEX idx_organizations_owner ON organizations(owner_user_id);

-- ============================================================
-- Organization Members
-- ============================================================
CREATE TABLE organization_members (
    id VARCHAR(32) PRIMARY KEY,
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id VARCHAR(64) NOT NULL,
    role VARCHAR(32) NOT NULL DEFAULT 'member',  -- owner, admin, member, viewer
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, user_id)
);

CREATE INDEX idx_org_members_org ON organization_members(organization_id);
CREATE INDEX idx_org_members_user ON organization_members(user_id);

-- ============================================================
-- Teams (within organizations)
-- ============================================================
CREATE TABLE teams (
    id VARCHAR(32) PRIMARY KEY,              -- team_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    description TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, name)
);

CREATE INDEX idx_teams_org ON teams(organization_id);

-- ============================================================
-- Team Members
-- ============================================================
CREATE TABLE team_members (
    id VARCHAR(32) PRIMARY KEY,
    team_id VARCHAR(32) NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    user_id VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(team_id, user_id)
);

CREATE INDEX idx_team_members_team ON team_members(team_id);
CREATE INDEX idx_team_members_user ON team_members(user_id);

-- ============================================================
-- Audit Logs
-- ============================================================
CREATE TABLE audit_logs (
    id BIGSERIAL PRIMARY KEY,
    actor_id VARCHAR(64) NOT NULL,           -- User or API Key ID
    actor_type VARCHAR(32) NOT NULL,         -- user, api_key, system
    actor_ip VARCHAR(45),                    -- IPv4 or IPv6
    organization_id VARCHAR(32),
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

-- ============================================================
-- Add foreign keys for organization references
-- ============================================================
ALTER TABLE model_providers ADD CONSTRAINT fk_providers_org
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE endpoints ADD CONSTRAINT fk_endpoints_org
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE api_keys ADD CONSTRAINT fk_api_keys_org
    FOREIGN KEY (organization_id) REFERENCES organizations(id);

-- ============================================================
-- Insert default pricing for common models
-- ============================================================
INSERT INTO model_pricing (id, provider_type, model_pattern, input_price_per_million, output_price_per_million)
VALUES
    -- OpenAI GPT-4
    ('price_gpt4o', 'openai', 'gpt-4o%', 2500000, 10000000),  -- $2.50/$10.00
    ('price_gpt4o_mini', 'openai', 'gpt-4o-mini%', 150000, 600000),  -- $0.15/$0.60
    ('price_gpt4_turbo', 'openai', 'gpt-4-turbo%', 10000000, 30000000),  -- $10/$30
    ('price_gpt35', 'openai', 'gpt-3.5-turbo%', 500000, 1500000),  -- $0.50/$1.50
    -- Anthropic Claude
    ('price_claude_opus', 'anthropic', 'claude-3-opus%', 15000000, 75000000),  -- $15/$75
    ('price_claude_sonnet', 'anthropic', 'claude-3-5-sonnet%', 3000000, 15000000),  -- $3/$15
    ('price_claude_haiku', 'anthropic', 'claude-3-haiku%', 250000, 1250000),  -- $0.25/$1.25
    -- Default fallback
    ('price_default', 'default', '%', 1000000, 3000000);  -- $1/$3
