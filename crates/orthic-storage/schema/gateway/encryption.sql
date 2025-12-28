-- Gateway: Encryption Keys
-- Tables: encryption_keys

-- ============================================================
-- Encryption Keys (for key rotation)
-- ============================================================
CREATE TABLE encryption_keys (
    id VARCHAR(64) PRIMARY KEY,
    key_type VARCHAR(32) NOT NULL,
    encrypted_key TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ,
    rotated_at TIMESTAMPTZ
);

CREATE INDEX idx_encryption_keys_active ON encryption_keys(is_active) WHERE is_active = true;
CREATE INDEX idx_encryption_keys_type ON encryption_keys(key_type);
