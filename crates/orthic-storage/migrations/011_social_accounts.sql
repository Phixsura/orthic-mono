-- Social accounts table for OAuth/social login
-- Stores links between local users and social provider accounts

-- ============================================================
-- Social Accounts Table
-- ============================================================

CREATE TABLE IF NOT EXISTS social_accounts (
    id VARCHAR(64) PRIMARY KEY,                        -- sa_xxx
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(32) NOT NULL,                     -- google, github, wechat, apple
    provider_user_id VARCHAR(255) NOT NULL,            -- Provider's unique user ID
    email VARCHAR(255),                                -- Email from provider (may be null for WeChat)
    display_name VARCHAR(255),                         -- Display name from provider
    avatar_url TEXT,                                   -- Avatar URL from provider
    raw_profile JSONB,                                 -- Full profile data from provider
    wechat_union_id VARCHAR(255),                      -- WeChat UnionID for cross-app identity
    last_login_at TIMESTAMPTZ,                         -- Last login via this social account
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- Unique constraint: one provider account can only link to one user
    CONSTRAINT uq_social_accounts_provider UNIQUE (provider, provider_user_id)
);

-- Index for finding accounts by user
CREATE INDEX IF NOT EXISTS idx_social_accounts_user_id
    ON social_accounts(user_id);

-- Index for WeChat UnionID lookup
CREATE INDEX IF NOT EXISTS idx_social_accounts_wechat_union_id
    ON social_accounts(wechat_union_id)
    WHERE wechat_union_id IS NOT NULL;

-- ============================================================
-- Social Merge Tokens Table
-- ============================================================

-- Used when a social login matches an existing user by email
-- and we need user confirmation before merging accounts

CREATE TABLE IF NOT EXISTS social_merge_tokens (
    id VARCHAR(64) PRIMARY KEY,                        -- smt_xxx
    existing_user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(32) NOT NULL,                     -- Social provider
    provider_user_id VARCHAR(255) NOT NULL,            -- Provider's user ID
    profile_json JSONB NOT NULL,                       -- Cached SocialProfile for merge confirmation
    token_hash VARCHAR(64) NOT NULL,                   -- SHA256 hash of token
    expires_at TIMESTAMPTZ NOT NULL,                   -- Token expiration
    used_at TIMESTAMPTZ,                               -- When the merge was confirmed
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Index for token lookup (only check unused, unexpired tokens)
CREATE INDEX IF NOT EXISTS idx_social_merge_tokens_hash
    ON social_merge_tokens(token_hash)
    WHERE used_at IS NULL;

-- Index for cleanup job
CREATE INDEX IF NOT EXISTS idx_social_merge_tokens_expires
    ON social_merge_tokens(expires_at)
    WHERE used_at IS NULL;

-- ============================================================
-- Comments
-- ============================================================

COMMENT ON TABLE social_accounts IS 'Links between local users and social login providers';
COMMENT ON COLUMN social_accounts.provider IS 'Social provider: google, github, wechat, apple';
COMMENT ON COLUMN social_accounts.provider_user_id IS 'Unique user ID from the social provider';
COMMENT ON COLUMN social_accounts.wechat_union_id IS 'WeChat UnionID for cross-app identity within same enterprise';
COMMENT ON COLUMN social_accounts.raw_profile IS 'Full JSON profile from provider (for debugging/auditing)';

COMMENT ON TABLE social_merge_tokens IS 'Temporary tokens for confirming social account merge';
COMMENT ON COLUMN social_merge_tokens.token_hash IS 'SHA256 hash of the merge confirmation token';
