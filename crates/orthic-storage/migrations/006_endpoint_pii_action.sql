-- Add endpoint-level PII action override
-- Allows per-endpoint PII detection policy
--
-- NULL = Use tenant/global Settings default
-- "block" = Block requests with PII
-- "mask" = Mask PII and continue
-- "log_only" = Log PII but continue
-- "disabled" = Skip PII detection

ALTER TABLE endpoints
ADD COLUMN IF NOT EXISTS pii_action VARCHAR(32) DEFAULT NULL;

COMMENT ON COLUMN endpoints.pii_action IS 'Endpoint-level PII action override. NULL uses Settings default.';

-- Index for filtering endpoints by pii_action
CREATE INDEX IF NOT EXISTS idx_endpoints_pii_action
ON endpoints(pii_action) WHERE pii_action IS NOT NULL;
