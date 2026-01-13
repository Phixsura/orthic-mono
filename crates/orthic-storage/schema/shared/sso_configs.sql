-- Shared: SSO Configurations
-- Tables: sso_configs
--
-- Stores SSO (Single Sign-On) configurations for enterprise organizations.
--
-- provider_type:
--   - saml: SAML 2.0 protocol
--   - oidc: OpenID Connect protocol
--   - ldap: LDAP/Active Directory

-- ============================================================
-- SSO Configurations
-- ============================================================
CREATE TABLE sso_configs (
    id VARCHAR(64) PRIMARY KEY,                   -- sso_xxx
    organization_id VARCHAR(64) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,                   -- Display name for the SSO config
    provider_type VARCHAR(32) NOT NULL,           -- saml, oidc, ldap
    enabled BOOLEAN NOT NULL DEFAULT FALSE,       -- Whether SSO is active
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,    -- Primary SSO config for the org

    -- Common settings
    domain_hints TEXT[],                          -- Email domains that trigger this SSO
    auto_provision BOOLEAN NOT NULL DEFAULT TRUE, -- Auto-create users on first login (JIT)
    default_role_id VARCHAR(64),                  -- Role to assign to new users

    -- SAML configuration
    saml_entity_id TEXT,                          -- IdP Entity ID
    saml_sso_url TEXT,                            -- IdP SSO URL
    saml_slo_url TEXT,                            -- IdP SLO URL (optional)
    saml_certificate TEXT,                        -- IdP X.509 Certificate
    saml_request_signing BOOLEAN DEFAULT FALSE,   -- Sign authentication requests
    saml_want_assertions_signed BOOLEAN DEFAULT TRUE,
    saml_name_id_format VARCHAR(128),             -- NameID format

    -- OIDC configuration
    oidc_issuer TEXT,                             -- OIDC Issuer URL
    oidc_client_id TEXT,                          -- OIDC Client ID
    oidc_client_secret_encrypted TEXT,            -- Encrypted client secret
    oidc_scopes TEXT[] DEFAULT ARRAY['openid', 'email', 'profile'],
    oidc_authorization_url TEXT,                  -- Override authorization endpoint
    oidc_token_url TEXT,                          -- Override token endpoint
    oidc_userinfo_url TEXT,                       -- Override userinfo endpoint
    oidc_jwks_url TEXT,                           -- JWKS URL for signature verification

    -- LDAP configuration
    ldap_url TEXT,                                -- LDAP server URL (ldap:// or ldaps://)
    ldap_bind_dn TEXT,                            -- Bind DN for LDAP queries
    ldap_bind_password_encrypted TEXT,            -- Encrypted bind password
    ldap_base_dn TEXT,                            -- Base DN for user search
    ldap_user_filter TEXT,                        -- User search filter template
    ldap_group_filter TEXT,                       -- Group search filter template
    ldap_email_attribute VARCHAR(64) DEFAULT 'mail',
    ldap_name_attribute VARCHAR(64) DEFAULT 'displayName',
    ldap_use_tls BOOLEAN DEFAULT TRUE,            -- Use StartTLS
    ldap_skip_verify BOOLEAN DEFAULT FALSE,       -- Skip TLS verification (dev only)

    -- Attribute mapping (JSON)
    attribute_mapping JSONB DEFAULT '{}',         -- Map IdP attributes to user fields

    -- Metadata
    metadata JSONB DEFAULT '{}',                  -- Additional provider-specific settings
    last_sync_at TIMESTAMPTZ,                     -- Last successful sync (for LDAP)
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- Constraints
    CONSTRAINT chk_sso_provider_type CHECK (provider_type IN ('saml', 'oidc', 'ldap')),
    CONSTRAINT uq_org_sso_name UNIQUE (organization_id, name)
);

CREATE INDEX idx_sso_configs_org ON sso_configs(organization_id);
CREATE INDEX idx_sso_configs_provider ON sso_configs(provider_type);
CREATE INDEX idx_sso_configs_enabled ON sso_configs(organization_id) WHERE enabled = TRUE;
CREATE INDEX idx_sso_configs_primary ON sso_configs(organization_id) WHERE is_primary = TRUE;
CREATE INDEX idx_sso_configs_domains ON sso_configs USING GIN(domain_hints);
