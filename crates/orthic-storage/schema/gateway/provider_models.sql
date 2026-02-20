-- Gateway: Provider Models
-- Stores discovered models from providers for persistent management

CREATE TABLE provider_models (
    id VARCHAR(32) PRIMARY KEY,
    provider_id VARCHAR(32) NOT NULL REFERENCES model_providers(id) ON DELETE CASCADE,
    model_id VARCHAR(255) NOT NULL,              -- Model identifier (e.g., gpt-4o, claude-3-opus)
    display_name VARCHAR(255),                   -- Display name for UI
    owned_by VARCHAR(128),                       -- Model owner (e.g., openai, anthropic)
    enabled BOOLEAN NOT NULL DEFAULT true,       -- Whether the model is enabled for use
    capabilities JSONB,                          -- Model capabilities (chat, vision, tools, etc.)
    context_length INT,                          -- Context window size
    metadata JSONB,                              -- Additional metadata
    discovered_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),  -- First discovery timestamp
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider_id, model_id)
);

-- Index for listing models by provider
CREATE INDEX idx_provider_models_provider ON provider_models(provider_id);

-- Partial index for efficiently querying enabled models
CREATE INDEX idx_provider_models_enabled ON provider_models(provider_id, enabled) WHERE enabled = true;

-- Index for searching by model_id across providers
CREATE INDEX idx_provider_models_model_id ON provider_models(model_id);
