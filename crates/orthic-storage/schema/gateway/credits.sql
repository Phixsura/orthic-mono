-- Gateway: Credit Accounts and Transactions
-- Tables: credit_accounts, credit_transactions

-- ============================================================
-- Credit Accounts
-- ============================================================
CREATE TABLE credit_accounts (
    id VARCHAR(32) PRIMARY KEY,
    workspace_id VARCHAR(64) NOT NULL UNIQUE,
    balance BIGINT NOT NULL DEFAULT 0,  -- in microcents
    currency VARCHAR(3) NOT NULL DEFAULT 'USD',
    credit_limit BIGINT DEFAULT 0,  -- negative balance allowed up to this
    status VARCHAR(32) NOT NULL DEFAULT 'active',
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_credit_workspace ON credit_accounts(workspace_id);
CREATE INDEX idx_credit_status ON credit_accounts(status);
CREATE INDEX idx_credit_balance ON credit_accounts(balance) WHERE status = 'active';

-- ============================================================
-- Credit Transactions
-- ============================================================
CREATE TABLE credit_transactions (
    id BIGSERIAL PRIMARY KEY,
    account_id VARCHAR(32) NOT NULL REFERENCES credit_accounts(id),
    type VARCHAR(32) NOT NULL,  -- 'topup', 'usage', 'refund', 'adjustment'
    amount BIGINT NOT NULL,  -- positive for credit, negative for debit
    balance_after BIGINT NOT NULL,
    reference_id VARCHAR(64),  -- usage_record_id or payment_id
    description TEXT,
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_txn_account ON credit_transactions(account_id, created_at);
CREATE INDEX idx_txn_type ON credit_transactions(type, created_at);
CREATE INDEX idx_txn_reference ON credit_transactions(reference_id);
