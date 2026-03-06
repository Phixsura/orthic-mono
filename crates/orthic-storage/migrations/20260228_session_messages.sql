-- Extend lm_sessions with managed context and statistics
ALTER TABLE lm_sessions ADD COLUMN IF NOT EXISTS managed_context BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE lm_sessions ADD COLUMN IF NOT EXISTS max_context_tokens INTEGER;
ALTER TABLE lm_sessions ADD COLUMN IF NOT EXISTS total_input_tokens BIGINT NOT NULL DEFAULT 0;
ALTER TABLE lm_sessions ADD COLUMN IF NOT EXISTS total_output_tokens BIGINT NOT NULL DEFAULT 0;
ALTER TABLE lm_sessions ADD COLUMN IF NOT EXISTS total_cost_microcents BIGINT NOT NULL DEFAULT 0;

-- Session messages: stores individual conversation turns for managed context.
-- A single turn may produce multiple messages of the same role (e.g., multiple
-- tool results), so we use (session_id, turn_index, role, sequence) as the
-- composite key instead of a UNIQUE(session_id, turn_index, role) constraint.
CREATE TABLE IF NOT EXISTS session_messages (
    id BIGSERIAL PRIMARY KEY,
    session_id VARCHAR(64) NOT NULL,
    turn_index INTEGER NOT NULL,
    role VARCHAR(16) NOT NULL,
    sequence INTEGER NOT NULL DEFAULT 0,
    content JSONB NOT NULL,
    name VARCHAR(128),
    token_count INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(session_id, turn_index, role, sequence)
);

CREATE INDEX IF NOT EXISTS idx_session_messages_session ON session_messages(session_id, turn_index);
