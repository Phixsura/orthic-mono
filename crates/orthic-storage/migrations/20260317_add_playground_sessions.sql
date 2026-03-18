-- Playground Sessions: stores user playground/sandbox conversation sessions.
-- Messages are stored inline as JSONB for simplicity (no per-message queries needed).

CREATE TABLE IF NOT EXISTS playground_sessions (
    id VARCHAR(64) PRIMARY KEY,
    workspace_id VARCHAR(64) NOT NULL,
    organization_id VARCHAR(64) NOT NULL,
    name VARCHAR(256) NOT NULL,
    route_name VARCHAR(128),
    messages JSONB NOT NULL DEFAULT '[]'::jsonb,
    settings JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_playground_sessions_workspace
    ON playground_sessions(workspace_id, updated_at DESC);
