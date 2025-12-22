-- Encryption Keys Storage
-- Supports both single-tenant (instance) and multi-tenant (organization) deployment modes

-- ============================================================
-- Encryption Keys
-- ============================================================
CREATE TABLE encryption_keys (
    id VARCHAR(32) PRIMARY KEY,              -- dek_xxx
    scope_type VARCHAR(20) NOT NULL,         -- 'platform' | 'organization' | 'instance'
    scope_id VARCHAR(32),                    -- org_id (null for platform/instance)
    encrypted_dek BYTEA NOT NULL,            -- DEK encrypted with Master Key
    dek_nonce BYTEA NOT NULL,                -- AES-GCM nonce (12 bytes)
    version INT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    rotated_at TIMESTAMPTZ,

    UNIQUE(scope_type, scope_id)
);

CREATE INDEX idx_encryption_keys_scope ON encryption_keys(scope_type, scope_id);

-- ============================================================
-- Add encrypted API key columns to providers
-- ============================================================
ALTER TABLE model_providers
    ADD COLUMN api_key_encrypted BYTEA,
    ADD COLUMN api_key_nonce BYTEA;

-- Comment explaining migration path:
-- Existing providers with plaintext api_key will need to be migrated.
-- New providers should use api_key_encrypted + api_key_nonce.
-- Eventually api_key column can be dropped once all keys are migrated.
