-- Add trace context columns to chat_logs for end-to-end request tracing.
-- These are nullable so existing rows are unaffected.

ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS trace_id VARCHAR(128);
ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS span_id VARCHAR(128);
ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS parent_span_id VARCHAR(128);
ALTER TABLE chat_logs ADD COLUMN IF NOT EXISTS session_id VARCHAR(128);

-- Partial indexes: only index rows that have trace/session data
CREATE INDEX IF NOT EXISTS idx_chat_logs_trace_id
    ON chat_logs (trace_id, created_at DESC)
    WHERE trace_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_chat_logs_session_id
    ON chat_logs (session_id, created_at DESC)
    WHERE session_id IS NOT NULL;
