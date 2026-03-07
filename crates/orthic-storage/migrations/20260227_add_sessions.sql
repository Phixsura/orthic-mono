-- Session tracking columns on chat_logs
ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS session_id VARCHAR(64);
ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS response_id VARCHAR(64);
ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS previous_response_id VARCHAR(64);
CREATE INDEX IF NOT EXISTS idx_chat_logs_session_id ON chat_logs(session_id);
CREATE INDEX IF NOT EXISTS idx_chat_logs_response_id ON chat_logs(response_id);

-- Session lifecycle table
CREATE TABLE IF NOT EXISTS lm_sessions (
    id VARCHAR(64) PRIMARY KEY,
    workspace_id VARCHAR(64) NOT NULL,
    organization_id VARCHAR(64) NOT NULL,
    api_key_id VARCHAR(36),
    model VARCHAR(128),
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    max_turns INTEGER DEFAULT 100,
    current_turn INTEGER NOT NULL DEFAULT 0,
    last_response_id VARCHAR(64),
    system_prompt TEXT,
    metadata JSONB,
    expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_lm_sessions_workspace ON lm_sessions(workspace_id);
CREATE INDEX IF NOT EXISTS idx_lm_sessions_status ON lm_sessions(status);
CREATE INDEX IF NOT EXISTS idx_lm_sessions_expires ON lm_sessions(expires_at);
