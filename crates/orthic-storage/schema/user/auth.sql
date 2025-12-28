-- User: Authentication Helpers
-- Tables: password_reset_tokens, phone_verification_codes, phone_verifications,
--         mfa_recovery_codes, auth_audit_logs, organization_invitations

-- ============================================================
-- Password Reset Tokens
-- ============================================================
CREATE TABLE password_reset_tokens (
    id VARCHAR(64) PRIMARY KEY,                     -- prt_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(128) NOT NULL,               -- SHA-256 hash
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_pwd_reset_user ON password_reset_tokens(user_id);
CREATE INDEX idx_pwd_reset_token ON password_reset_tokens(token_hash);

-- ============================================================
-- Phone Verification Codes
-- ============================================================
CREATE TABLE phone_verification_codes (
    id VARCHAR(64) PRIMARY KEY,
    phone VARCHAR(32) NOT NULL,
    code_hash VARCHAR(128) NOT NULL,
    purpose VARCHAR(32) NOT NULL,
    attempts INT NOT NULL DEFAULT 0,
    expires_at TIMESTAMPTZ NOT NULL,
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_phone_codes_phone ON phone_verification_codes(phone);
CREATE INDEX idx_phone_codes_expires ON phone_verification_codes(expires_at);

-- ============================================================
-- Phone Verifications (legacy name compatibility)
-- ============================================================
CREATE TABLE phone_verifications (
    id VARCHAR(64) PRIMARY KEY,                     -- pvc_xxx
    phone VARCHAR(32) NOT NULL,
    code_hash VARCHAR(128) NOT NULL,                -- SHA-256 hash
    purpose VARCHAR(32) NOT NULL,                   -- login, registration, verification
    attempts INT NOT NULL DEFAULT 0,
    expires_at TIMESTAMPTZ NOT NULL,
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_phone_verify_phone ON phone_verifications(phone);
CREATE INDEX idx_phone_verify_expires ON phone_verifications(expires_at);

-- ============================================================
-- MFA Recovery Codes
-- ============================================================
CREATE TABLE mfa_recovery_codes (
    id VARCHAR(64) PRIMARY KEY,
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_hash VARCHAR(128) NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_mfa_recovery_user ON mfa_recovery_codes(user_id);
CREATE INDEX idx_mfa_recovery_code ON mfa_recovery_codes(code_hash);

-- ============================================================
-- Authentication Audit Logs
-- ============================================================
CREATE TABLE auth_audit_logs (
    id VARCHAR(64) PRIMARY KEY,                     -- aal_xxx
    event_type VARCHAR(64) NOT NULL,                -- login_success, login_failed, etc.
    user_id VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE SET NULL,
    details JSONB DEFAULT '{}',
    ip_address VARCHAR(45),
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_auth_audit_type ON auth_audit_logs(event_type, created_at);
CREATE INDEX idx_auth_audit_user ON auth_audit_logs(user_id, created_at) WHERE user_id IS NOT NULL;
CREATE INDEX idx_auth_audit_org ON auth_audit_logs(organization_id, created_at) WHERE organization_id IS NOT NULL;
CREATE INDEX idx_auth_audit_created ON auth_audit_logs(created_at);

-- ============================================================
-- Organization Invitations
-- ============================================================
CREATE TABLE organization_invitations (
    id VARCHAR(64) PRIMARY KEY,                     -- inv_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL UNIQUE,               -- Secure random code
    role VARCHAR(32) NOT NULL DEFAULT 'member',
    email VARCHAR(255),                              -- Optional: restrict to email
    max_uses INT,                                    -- Optional: max uses
    use_count INT NOT NULL DEFAULT 0,
    created_by VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_invitations_org ON organization_invitations(organization_id);
CREATE INDEX idx_invitations_code ON organization_invitations(code);
CREATE INDEX idx_invitations_email ON organization_invitations(email) WHERE email IS NOT NULL;
