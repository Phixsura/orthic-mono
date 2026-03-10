-- User: Core User Tables
-- Tables: users, user_passwords, user_sessions

-- ============================================================
-- Users
-- ============================================================
CREATE TABLE users (
    id VARCHAR(64) PRIMARY KEY,                    -- usr_xxx (UUID)
    email VARCHAR(255) NOT NULL UNIQUE,            -- Primary email
    email_verified BOOLEAN NOT NULL DEFAULT FALSE,
    display_name VARCHAR(255),
    avatar_url TEXT,
    locale VARCHAR(16) NOT NULL DEFAULT 'en-US',
    phone VARCHAR(32),                              -- E.164 format
    phone_verified BOOLEAN NOT NULL DEFAULT FALSE,
    mfa_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    mfa_secret TEXT,                                -- TOTP secret (encrypted)
    status VARCHAR(32) NOT NULL DEFAULT 'pending', -- pending, active, suspended, locked
    failed_login_count INT NOT NULL DEFAULT 0,
    locked_until TIMESTAMPTZ,
    last_login_at TIMESTAMPTZ,
    last_login_ip VARCHAR(45),                      -- IPv4/IPv6
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ                          -- Soft delete
);

CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_phone ON users(phone) WHERE phone IS NOT NULL;
CREATE INDEX idx_users_status ON users(status);
CREATE INDEX idx_users_deleted ON users(deleted_at) WHERE deleted_at IS NOT NULL;

-- ============================================================
-- User Passwords
-- Separate table for security (can be excluded from general user queries)
-- ============================================================
CREATE TABLE user_passwords (
    user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL,                    -- Argon2id hash
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ============================================================
-- User Sessions (for refresh token tracking)
-- ============================================================
CREATE TABLE user_sessions (
    id VARCHAR(64) PRIMARY KEY,                     -- sess_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(128) NOT NULL,               -- SHA-256 of refresh token
    token_family VARCHAR(64) NOT NULL,              -- For rotation detection
    auth_method VARCHAR(32) NOT NULL,               -- password, sso, phone, social
    organization_id VARCHAR(64),                    -- Current org context (optional)
    ip_address VARCHAR(45),
    user_agent TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    last_active_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_sessions_user ON user_sessions(user_id);
CREATE INDEX idx_sessions_token_hash ON user_sessions(token_hash);
CREATE INDEX idx_sessions_family ON user_sessions(token_family);
CREATE INDEX idx_sessions_active ON user_sessions(user_id, revoked_at) WHERE revoked_at IS NULL;
