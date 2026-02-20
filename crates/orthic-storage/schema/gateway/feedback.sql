-- Gateway: Request Feedback
-- Tables: request_feedback, request_feedback_history
-- User feedback on LLM responses (like Helicone)
-- With full audit trail for compliance

-- ============================================================
-- Request Feedback (Current State)
-- ============================================================
CREATE TABLE request_feedback (
    id              BIGSERIAL PRIMARY KEY,

    -- Reference to the original request
    logid           VARCHAR(34) NOT NULL,    -- References chat_logs.logid

    -- Ownership context
    workspace_id    VARCHAR(64) NOT NULL,
    organization_id VARCHAR(64),
    api_key_id      VARCHAR(32),             -- Optional: which API key submitted feedback

    -- Feedback content
    rating          SMALLINT NOT NULL,       -- 1 = positive (thumbs up), -1 = negative (thumbs down)
    comment         TEXT,                    -- Optional user comment
    tags            TEXT[],                  -- Optional tags like "accurate", "helpful", "incorrect"

    -- Context from original request (denormalized for query performance)
    model           VARCHAR(128),
    route_id        VARCHAR(64),
    provider_id     VARCHAR(64),             -- Which provider served this request

    -- Metadata
    feedback_source VARCHAR(32) DEFAULT 'api',  -- gateway_api, console, header, sdk
    user_id         VARCHAR(64),             -- Optional: Orthic platform user (from JWT)
    end_user_id     VARCHAR(128),            -- Optional: Enterprise customer's end user ID

    -- Audit fields
    version         INTEGER NOT NULL DEFAULT 1,  -- Optimistic locking / change counter
    created_by_id   VARCHAR(64) NOT NULL,    -- Who created: user_id or api_key_id
    created_by_type VARCHAR(16) NOT NULL,    -- user, api_key, system
    updated_by_id   VARCHAR(64),             -- Who last updated
    updated_by_type VARCHAR(16),             -- user, api_key, system

    -- Timestamps
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Unique constraint: one feedback per request per workspace
CREATE UNIQUE INDEX idx_request_feedback_logid_ws ON request_feedback (logid, workspace_id);

-- Query indexes
CREATE INDEX idx_request_feedback_workspace_id ON request_feedback (workspace_id, created_at DESC);
CREATE INDEX idx_request_feedback_rating ON request_feedback (workspace_id, rating, created_at DESC);
CREATE INDEX idx_request_feedback_route_id ON request_feedback (route_id, created_at DESC) WHERE route_id IS NOT NULL;
CREATE INDEX idx_request_feedback_model ON request_feedback (model, created_at DESC) WHERE model IS NOT NULL;
CREATE INDEX idx_request_feedback_provider ON request_feedback (provider_id, created_at DESC) WHERE provider_id IS NOT NULL;
CREATE INDEX idx_request_feedback_end_user ON request_feedback (workspace_id, end_user_id, created_at DESC) WHERE end_user_id IS NOT NULL;

-- Audit indexes
CREATE INDEX idx_request_feedback_created_by ON request_feedback (created_by_id, created_at DESC);
CREATE INDEX idx_request_feedback_updated_at ON request_feedback (workspace_id, updated_at DESC);

-- ============================================================
-- Request Feedback History (Audit Trail)
-- Stores previous versions before any update/delete
-- ============================================================
CREATE TABLE request_feedback_history (
    id              BIGSERIAL PRIMARY KEY,

    -- Reference to original feedback
    feedback_id     BIGINT NOT NULL,         -- References request_feedback.id

    -- Snapshot of all fields at this version
    logid           VARCHAR(34) NOT NULL,
    workspace_id    VARCHAR(64) NOT NULL,
    organization_id VARCHAR(64),
    api_key_id      VARCHAR(32),
    rating          SMALLINT NOT NULL,
    comment         TEXT,
    tags            TEXT[],
    model           VARCHAR(128),
    route_id        VARCHAR(64),
    provider_id     VARCHAR(64),
    feedback_source VARCHAR(32),
    user_id         VARCHAR(64),
    end_user_id     VARCHAR(128),

    -- Version info
    version         INTEGER NOT NULL,        -- Version number of this snapshot

    -- Change metadata
    operation       VARCHAR(16) NOT NULL,    -- update, delete
    changed_by_id   VARCHAR(64) NOT NULL,    -- Who made this change
    changed_by_type VARCHAR(16) NOT NULL,    -- user, api_key, system
    changed_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    change_reason   TEXT,                    -- Optional reason for change

    -- What changed (for quick filtering)
    changed_fields  TEXT[]                   -- Array of field names that changed
);

-- History indexes
CREATE INDEX idx_feedback_history_feedback_id ON request_feedback_history (feedback_id, version DESC);
CREATE INDEX idx_feedback_history_workspace ON request_feedback_history (workspace_id, changed_at DESC);
CREATE INDEX idx_feedback_history_changed_by ON request_feedback_history (changed_by_id, changed_at DESC);
CREATE INDEX idx_feedback_history_operation ON request_feedback_history (operation, changed_at DESC);

-- Comments for request_feedback
COMMENT ON TABLE request_feedback IS 'User feedback on LLM responses. One feedback per request per workspace. Fully auditable.';
COMMENT ON COLUMN request_feedback.logid IS 'References chat_logs.logid for the original request';
COMMENT ON COLUMN request_feedback.rating IS 'Feedback rating: 1 = positive (thumbs up), -1 = negative (thumbs down)';
COMMENT ON COLUMN request_feedback.tags IS 'Optional categorization tags like accurate, helpful, incorrect, etc.';
COMMENT ON COLUMN request_feedback.feedback_source IS 'Source of feedback: gateway_api, console, header, sdk';
COMMENT ON COLUMN request_feedback.provider_id IS 'Provider that served the original request (for provider-level analytics)';
COMMENT ON COLUMN request_feedback.end_user_id IS 'Enterprise customers end user ID for B2B2C scenarios';
COMMENT ON COLUMN request_feedback.version IS 'Change counter for optimistic locking and audit trail';
COMMENT ON COLUMN request_feedback.created_by_id IS 'ID of user or API key that created this feedback';
COMMENT ON COLUMN request_feedback.created_by_type IS 'Type of creator: user (JWT), api_key (Gateway), system';
COMMENT ON COLUMN request_feedback.updated_by_id IS 'ID of user or API key that last updated this feedback';
COMMENT ON COLUMN request_feedback.updated_by_type IS 'Type of updater: user (JWT), api_key (Gateway), system';

-- Comments for request_feedback_history
COMMENT ON TABLE request_feedback_history IS 'Audit trail for feedback changes. Stores previous state before each update/delete.';
COMMENT ON COLUMN request_feedback_history.feedback_id IS 'References the original feedback record';
COMMENT ON COLUMN request_feedback_history.version IS 'Version number at the time of this snapshot';
COMMENT ON COLUMN request_feedback_history.operation IS 'Type of operation: update or delete';
COMMENT ON COLUMN request_feedback_history.changed_fields IS 'Array of field names that were modified in this change';
