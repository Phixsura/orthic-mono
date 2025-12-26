-- User: Social Accounts
-- Tables: social_accounts, social_merge_tokens

-- ============================================================
-- Social Accounts (Google, GitHub, WeChat, Apple)
-- ============================================================
CREATE TABLE social_accounts (
    id VARCHAR(64) PRIMARY KEY,                     -- sa_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(32) NOT NULL,                  -- google, github, wechat, apple
    provider_user_id VARCHAR(255) NOT NULL,
    email VARCHAR(255),
    display_name VARCHAR(255),
    avatar_url TEXT,
    access_token TEXT,                              -- Encrypted (optional, for API access)
    refresh_token TEXT,                             -- Encrypted (optional)
    token_expires_at TIMESTAMPTZ,
    raw_profile JSONB,
    wechat_union_id VARCHAR(255),                   -- WeChat cross-app ID
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider, provider_user_id)
);

CREATE INDEX idx_social_user ON social_accounts(user_id);
CREATE INDEX idx_social_provider ON social_accounts(provider, provider_user_id);
CREATE INDEX idx_social_wechat ON social_accounts(wechat_union_id) WHERE wechat_union_id IS NOT NULL;

-- ============================================================
-- Social Merge Tokens (for account linking)
-- ============================================================
CREATE TABLE social_merge_tokens (
    id VARCHAR(64) PRIMARY KEY,                     -- smt_xxx
    token_hash VARCHAR(128) NOT NULL UNIQUE,
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(32) NOT NULL,
    provider_user_id VARCHAR(255) NOT NULL,
    email VARCHAR(255),
    display_name VARCHAR(255),
    avatar_url TEXT,
    raw_profile JSONB,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_social_merge_token ON social_merge_tokens(token_hash);
CREATE INDEX idx_social_merge_user ON social_merge_tokens(user_id);
