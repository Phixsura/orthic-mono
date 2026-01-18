-- Add key_selection_mode column to model_providers
-- This defines how to select among multiple provider_keys

ALTER TABLE model_providers
ADD COLUMN IF NOT EXISTS key_selection_mode VARCHAR(20) NOT NULL DEFAULT 'weighted';

-- Values:
-- - weighted: Select based on weight (default)
-- - round_robin: Rotate through keys in order
-- - random: Random selection
-- - fallback: Try in priority order, use next on failure
-- - least_cost: Select key with lowest current_cost_usd

COMMENT ON COLUMN model_providers.key_selection_mode IS 'How to select among multiple provider_keys: weighted, round_robin, random, fallback, least_cost';
