-- User: Identity Providers (SSO)
-- Tables: identity_providers, user_identities

-- ============================================================
-- Identity Providers (SSO)
-- ============================================================
CREATE TABLE identity_providers (
    id VARCHAR(64) PRIMARY KEY,                     -- idp_xxx
    organization_id VARCHAR(64) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    protocol VARCHAR(16) NOT NULL,                  -- oidc, saml
    status VARCHAR(32) NOT NULL DEFAULT 'inactive', -- inactive, active, disabled
    nonce VARCHAR(255),                             -- OIDC state/nonce

    -- OIDC Configuration
    oidc_issuer_url TEXT,
    oidc_client_id VARCHAR(255),
    oidc_client_secret TEXT,                        -- Encrypted
    oidc_client_secret_encrypted TEXT,              -- AES-256-GCM encrypted
    oidc_client_secret_nonce TEXT,                  -- Encryption nonce
    oidc_scopes TEXT[] DEFAULT '{"openid", "email", "profile"}',

    -- SAML Configuration
    saml_entity_id VARCHAR(255),
    saml_sso_url TEXT,
    saml_slo_url TEXT,                              -- Single Logout URL
    saml_certificate TEXT,                          -- PEM format
    saml_nameid_format VARCHAR(255) DEFAULT 'urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress',
    saml_sign_requests BOOLEAN DEFAULT FALSE,
    saml_require_signed_response BOOLEAN DEFAULT TRUE,

    -- Provisioning
    auto_provision_users BOOLEAN DEFAULT TRUE,
    default_role_id VARCHAR(64),
    email_domains TEXT[],                           -- Restrict to domains

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_idp_org ON identity_providers(organization_id);
CREATE INDEX idx_idp_status ON identity_providers(status) WHERE status = 'active';

-- ============================================================
-- User Identities (SSO-linked identities)
-- ============================================================
CREATE TABLE user_identities (
    id VARCHAR(64) PRIMARY KEY,                     -- uid_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider_id VARCHAR(64) NOT NULL REFERENCES identity_providers(id) ON DELETE CASCADE,
    subject VARCHAR(255) NOT NULL,                  -- IdP's subject identifier
    email VARCHAR(255),
    raw_profile JSONB,
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider_id, subject)
);

CREATE INDEX idx_user_identities_user ON user_identities(user_id);
CREATE INDEX idx_user_identities_provider ON user_identities(provider_id);
