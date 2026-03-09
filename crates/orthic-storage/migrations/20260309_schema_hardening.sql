-- Migration: Schema Hardening
-- Date: 2026-03-09
--
-- Adds missing foreign keys, CHECK constraints, type fixes, and indexes
-- to improve data integrity and query performance.
--
-- All operations are idempotent (safe to re-run).

-- ============================================================
-- SECTION 1: Foreign Key Constraints (P1)
-- ============================================================

-- 1a. usage_records: make route_id and provider_id nullable, then add FKs.
--     API keys are soft-deleted so we intentionally omit an FK on api_key_id.

ALTER TABLE usage_records ALTER COLUMN route_id DROP NOT NULL;
ALTER TABLE usage_records ALTER COLUMN provider_id DROP NOT NULL;

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_usage_records_route'
          AND table_name = 'usage_records'
    ) THEN
        ALTER TABLE usage_records
            ADD CONSTRAINT fk_usage_records_route
            FOREIGN KEY (route_id) REFERENCES routes(id) ON DELETE SET NULL;
    END IF;
END $$;

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_usage_records_provider'
          AND table_name = 'usage_records'
    ) THEN
        ALTER TABLE usage_records
            ADD CONSTRAINT fk_usage_records_provider
            FOREIGN KEY (provider_id) REFERENCES model_providers(id) ON DELETE SET NULL;
    END IF;
END $$;

-- 1b. usage_costs: FK on usage_record_id → usage_records(id) ON DELETE CASCADE

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_usage_costs_usage_record'
          AND table_name = 'usage_costs'
    ) THEN
        ALTER TABLE usage_costs
            ADD CONSTRAINT fk_usage_costs_usage_record
            FOREIGN KEY (usage_record_id) REFERENCES usage_records(id) ON DELETE CASCADE;
    END IF;
END $$;

-- 1c. alert_rules: FK on workspace_id → workspaces(id) ON DELETE CASCADE

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_alert_rules_workspace'
          AND table_name = 'alert_rules'
    ) THEN
        ALTER TABLE alert_rules
            ADD CONSTRAINT fk_alert_rules_workspace
            FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE;
    END IF;
END $$;

-- 1d. alert_history: FK on workspace_id → workspaces(id) ON DELETE CASCADE

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_alert_history_workspace'
          AND table_name = 'alert_history'
    ) THEN
        ALTER TABLE alert_history
            ADD CONSTRAINT fk_alert_history_workspace
            FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE;
    END IF;
END $$;

-- 1e. credit_accounts: FK on workspace_id → workspaces(id) ON DELETE RESTRICT
--     Prevents deleting a workspace that still has a credit balance.

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_credit_accounts_workspace'
          AND table_name = 'credit_accounts'
    ) THEN
        ALTER TABLE credit_accounts
            ADD CONSTRAINT fk_credit_accounts_workspace
            FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE RESTRICT;
    END IF;
END $$;

-- 1f. lm_sessions: FK on workspace_id → workspaces(id) ON DELETE CASCADE

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_lm_sessions_workspace'
          AND table_name = 'lm_sessions'
    ) THEN
        ALTER TABLE lm_sessions
            ADD CONSTRAINT fk_lm_sessions_workspace
            FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE;
    END IF;
END $$;

-- 1g. session_messages: FK on session_id → lm_sessions(id) ON DELETE CASCADE

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_session_messages_session'
          AND table_name = 'session_messages'
    ) THEN
        ALTER TABLE session_messages
            ADD CONSTRAINT fk_session_messages_session
            FOREIGN KEY (session_id) REFERENCES lm_sessions(id) ON DELETE CASCADE;
    END IF;
END $$;

-- 1h. organizations: FK on owner_user_id → users(id) ON DELETE RESTRICT

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.table_constraints
        WHERE constraint_name = 'fk_organizations_owner'
          AND table_name = 'organizations'
    ) THEN
        ALTER TABLE organizations
            ADD CONSTRAINT fk_organizations_owner
            FOREIGN KEY (owner_user_id) REFERENCES users(id) ON DELETE RESTRICT;
    END IF;
END $$;


-- ============================================================
-- SECTION 2: CHECK Constraints (P2)
-- ============================================================

-- 2a. credit_accounts.status
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_credit_accounts_status'
    ) THEN
        ALTER TABLE credit_accounts
            ADD CONSTRAINT chk_credit_accounts_status
            CHECK (status IN ('active', 'suspended', 'closed'));
    END IF;
END $$;

-- 2b. credit_transactions.type
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_credit_transactions_type'
    ) THEN
        ALTER TABLE credit_transactions
            ADD CONSTRAINT chk_credit_transactions_type
            CHECK (type IN ('topup', 'usage', 'refund', 'adjustment'));
    END IF;
END $$;

-- 2c. chat_logs.status
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_chat_logs_status'
    ) THEN
        ALTER TABLE chat_logs
            ADD CONSTRAINT chk_chat_logs_status
            CHECK (status IN ('success', 'error', 'rate_limited', 'quota_exceeded', 'blocked'));
    END IF;
END $$;

-- 2d. chat_logs.risk_level (nullable)
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_chat_logs_risk_level'
    ) THEN
        ALTER TABLE chat_logs
            ADD CONSTRAINT chk_chat_logs_risk_level
            CHECK (risk_level IS NULL OR risk_level IN ('none', 'low', 'medium', 'high', 'critical'));
    END IF;
END $$;

-- 2e. route_configs.strategy
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_route_configs_strategy'
    ) THEN
        ALTER TABLE route_configs
            ADD CONSTRAINT chk_route_configs_strategy
            CHECK (strategy IN ('single', 'fallback', 'weighted', 'round_robin'));
    END IF;
END $$;

-- 2f. provider_keys.health_status
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_provider_keys_health_status'
    ) THEN
        ALTER TABLE provider_keys
            ADD CONSTRAINT chk_provider_keys_health_status
            CHECK (health_status IN ('healthy', 'degraded', 'unhealthy'));
    END IF;
END $$;

-- 2g. provider_keys.weight (0-1000)
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_provider_keys_weight'
    ) THEN
        ALTER TABLE provider_keys
            ADD CONSTRAINT chk_provider_keys_weight
            CHECK (weight >= 0 AND weight <= 1000);
    END IF;
END $$;

-- 2h. webhook_deliveries.status
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_webhook_deliveries_status'
    ) THEN
        ALTER TABLE webhook_deliveries
            ADD CONSTRAINT chk_webhook_deliveries_status
            CHECK (status IN ('pending', 'success', 'failed', 'retrying'));
    END IF;
END $$;

-- 2i. model_pricing.source
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_model_pricing_source'
    ) THEN
        ALTER TABLE model_pricing
            ADD CONSTRAINT chk_model_pricing_source
            CHECK (source IN ('manual', 'litellm', 'provider_api', 'static_file'));
    END IF;
END $$;

-- 2j. model_providers.source
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_model_providers_source'
    ) THEN
        ALTER TABLE model_providers
            ADD CONSTRAINT chk_model_providers_source
            CHECK (source IN ('byok', 'platform'));
    END IF;
END $$;

-- 2k. model_providers.mode
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_model_providers_mode'
    ) THEN
        ALTER TABLE model_providers
            ADD CONSTRAINT chk_model_providers_mode
            CHECK (mode IN ('compatible', 'native'));
    END IF;
END $$;

-- 2l. users.status
DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_users_status'
    ) THEN
        ALTER TABLE users
            ADD CONSTRAINT chk_users_status
            CHECK (status IN ('pending', 'active', 'suspended', 'locked'));
    END IF;
END $$;


-- ============================================================
-- SECTION 3: Type Fixes (P2)
-- ============================================================
-- Several tables reference organizations.id (VARCHAR(64)) with a
-- VARCHAR(32) column. Widen to VARCHAR(64) to prevent truncation.

-- 3a. organization_invitations.organization_id: VARCHAR(32) → VARCHAR(64)
ALTER TABLE organization_invitations
    ALTER COLUMN organization_id TYPE VARCHAR(64);

-- 3b. auth_audit_logs.organization_id: VARCHAR(32) → VARCHAR(64)
ALTER TABLE auth_audit_logs
    ALTER COLUMN organization_id TYPE VARCHAR(64);

-- 3c. user_sessions.organization_id: VARCHAR(32) → VARCHAR(64)
ALTER TABLE user_sessions
    ALTER COLUMN organization_id TYPE VARCHAR(64);

-- 3d. identity_providers.organization_id: VARCHAR(32) → VARCHAR(64)
ALTER TABLE identity_providers
    ALTER COLUMN organization_id TYPE VARCHAR(64);


-- ============================================================
-- SECTION 4: Indexes (P2)
-- ============================================================

-- 4a. Partial index for debit-type usage transactions
CREATE INDEX IF NOT EXISTS idx_txn_account_usage
    ON credit_transactions(account_id, created_at)
    WHERE type = 'usage' AND amount < 0;

-- 4b. Composite index for session-scoped chat log queries
CREATE INDEX IF NOT EXISTS idx_chat_logs_session_org
    ON chat_logs(organization_id, session_id)
    WHERE session_id IS NOT NULL;

-- 4c. GIN index on webhook event arrays for efficient containment checks
CREATE INDEX IF NOT EXISTS idx_webhooks_events
    ON webhooks USING GIN(events)
    WHERE enabled = true;

-- 4d. Case-insensitive provider name lookup per workspace
CREATE INDEX IF NOT EXISTS idx_providers_workspace_name_lower
    ON model_providers(workspace_id, LOWER(name));


-- ============================================================
-- SECTION 5: Safety Constraint (P1)
-- ============================================================
-- BYOK providers must belong to a workspace. Only platform-managed
-- providers (source = 'platform') may have a NULL workspace_id.

DO $$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.check_constraints
        WHERE constraint_name = 'chk_model_providers_workspace_required'
    ) THEN
        ALTER TABLE model_providers
            ADD CONSTRAINT chk_model_providers_workspace_required
            CHECK (source = 'platform' OR workspace_id IS NOT NULL);
    END IF;
END $$;
