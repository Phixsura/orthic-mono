-- Phone Verification Codes Table
-- Stores phone verification codes for SMS-based login/verification

CREATE TABLE phone_verification_codes (
    id VARCHAR(64) PRIMARY KEY,                     -- pvc_xxx (UUID)
    phone VARCHAR(32) NOT NULL,                     -- E.164 format (+1234567890)
    code_hash VARCHAR(64) NOT NULL,                 -- SHA256 hash of verification code
    expires_at TIMESTAMPTZ NOT NULL,                -- Code expiration time (5 minutes)
    verified_at TIMESTAMPTZ,                        -- NULL = not verified yet
    attempts INT NOT NULL DEFAULT 0,                -- Failed verification attempts
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes for efficient lookup
CREATE INDEX idx_phone_verification_codes_phone ON phone_verification_codes(phone) WHERE verified_at IS NULL;
CREATE INDEX idx_phone_verification_codes_expires ON phone_verification_codes(expires_at) WHERE verified_at IS NULL;

-- Only keep most recent code per phone (enforce in application)
-- Cleanup old codes (called periodically by application)
COMMENT ON TABLE phone_verification_codes IS 'Stores phone verification codes with SHA256 hashing. Codes expire after 5 minutes by default.';
