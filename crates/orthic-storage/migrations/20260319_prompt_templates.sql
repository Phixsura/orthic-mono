-- Migration: Prompt Templates
-- Date: 2026-03-19
--
-- Standalone prompt template library with versioning.
-- Templates can be reused across routes and tested independently.

CREATE TABLE IF NOT EXISTS prompt_templates (
    id               TEXT PRIMARY KEY,
    workspace_id     TEXT NOT NULL,
    organization_id  TEXT NOT NULL,
    name             TEXT NOT NULL,
    description      TEXT,
    template         TEXT NOT NULL,
    mode             TEXT NOT NULL DEFAULT 'prepend',
    variables_schema JSONB,
    tags             TEXT[] NOT NULL DEFAULT '{}',
    is_published     BOOLEAN NOT NULL DEFAULT false,
    version          INTEGER NOT NULL DEFAULT 1,
    creator_id       TEXT NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(workspace_id, name, version)
);

CREATE INDEX IF NOT EXISTS idx_prompt_templates_workspace ON prompt_templates (workspace_id);
CREATE INDEX IF NOT EXISTS idx_prompt_templates_name ON prompt_templates (workspace_id, name);
CREATE INDEX IF NOT EXISTS idx_prompt_templates_tags ON prompt_templates USING GIN (tags);
