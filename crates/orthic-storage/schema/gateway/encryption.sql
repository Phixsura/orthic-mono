-- Gateway: Encryption Keys
-- Tables: encryption_keys
-- DEK (Data Encryption Key) management with scoped key derivation

-- ============================================================
-- Encryption Keys (scoped DEK storage)
-- ============================================================
CREATE TABLE encryption_keys (
    id VARCHAR(64) PRIMARY KEY,
    scope_type VARCHAR(32) NOT NULL,    -- platform, instance, organization
    scope_id VARCHAR(64),               -- NULL for platform/instance, org_id for organization
    encrypted_dek BYTEA NOT NULL,       -- AES-256-GCM encrypted DEK
    dek_nonce BYTEA NOT NULL,           -- Nonce used for DEK encryption
    version INTEGER NOT NULL DEFAULT 1, -- Key version for rotation tracking
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    rotated_at TIMESTAMPTZ,

    CONSTRAINT uq_encryption_keys_scope UNIQUE (scope_type, scope_id)
);

CREATE INDEX idx_encryption_keys_scope_type ON encryption_keys(scope_type);
