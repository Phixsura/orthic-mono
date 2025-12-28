-- MFA Recovery Codes Table
-- Stores hashed recovery codes for MFA backup authentication

CREATE TABLE mfa_recovery_codes (
    id VARCHAR(64) PRIMARY KEY,                     -- mrc_xxx (UUID)
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_hash VARCHAR(64) NOT NULL,                 -- SHA256 hash of recovery code
    used_at TIMESTAMPTZ,                            -- NULL = not used yet
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes for efficient lookup
CREATE INDEX idx_mfa_recovery_codes_user_id ON mfa_recovery_codes(user_id) WHERE used_at IS NULL;
CREATE INDEX idx_mfa_recovery_codes_hash ON mfa_recovery_codes(code_hash) WHERE used_at IS NULL;

-- Each user has multiple recovery codes (typically 10)
-- Once used, the code is marked with used_at timestamp
COMMENT ON TABLE mfa_recovery_codes IS 'Stores MFA recovery codes with SHA256 hashing. Each code can only be used once.';
