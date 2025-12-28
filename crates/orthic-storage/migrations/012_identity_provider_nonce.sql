-- Add encryption nonce column for OIDC client secrets
-- Used with AES-256-GCM encryption

ALTER TABLE identity_providers
    ADD COLUMN IF NOT EXISTS oidc_client_secret_nonce BYTEA;

-- Comment explaining the encryption scheme
COMMENT ON COLUMN identity_providers.oidc_client_secret IS 'AES-256-GCM encrypted client secret (base64 encoded ciphertext)';
COMMENT ON COLUMN identity_providers.oidc_client_secret_nonce IS 'AES-256-GCM nonce (12 bytes) for client secret decryption';
