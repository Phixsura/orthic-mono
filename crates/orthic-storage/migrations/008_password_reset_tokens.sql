-- Password Reset Tokens Table
-- Stores secure password reset tokens with SHA256 hashing

CREATE TABLE password_reset_tokens (
    id VARCHAR(64) PRIMARY KEY,                     -- prt_xxx (UUID)
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(64) NOT NULL,                -- SHA256 hash of actual token
    expires_at TIMESTAMPTZ NOT NULL,                -- Token expiration time
    used_at TIMESTAMPTZ,                            -- NULL = unused, timestamp = used
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes for efficient lookup
CREATE INDEX idx_password_reset_tokens_token_hash ON password_reset_tokens(token_hash) WHERE used_at IS NULL;
CREATE INDEX idx_password_reset_tokens_user ON password_reset_tokens(user_id);
CREATE INDEX idx_password_reset_tokens_expires ON password_reset_tokens(expires_at) WHERE used_at IS NULL;

-- Cleanup old tokens (called periodically by application)
COMMENT ON TABLE password_reset_tokens IS 'Stores password reset tokens with SHA256 hashing for security. Tokens expire after 1 hour by default.';
