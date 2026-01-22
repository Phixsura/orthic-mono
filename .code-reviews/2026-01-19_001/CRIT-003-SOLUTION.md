# CRIT-003: Credit Double-Spend Fix

## Problem
Race condition between balance check and deduction allows concurrent requests to overdraft.

## Solution
Use `SELECT ... FOR UPDATE` to lock the row during the transaction.

## Changes

### File: `crates/orthic-storage/src/billing.rs`

```rust
// Before
pub async fn charge(
    &self,
    workspace_id: &str,
    amount: i64,
    reference_id: &str,
    description: Option<&str>,
) -> Result<CreditTransaction, StorageError> {
    let account = self.get_or_create_account(workspace_id).await?;

    let available = account.balance + account.credit_limit.unwrap_or(0);
    if available < amount {
        return Err(StorageError::Invalid("insufficient balance".to_string()));
    }

    let mut tx = self.pool.begin().await?;
    // ... update balance
}

// After
pub async fn charge(
    &self,
    workspace_id: &str,
    amount: i64,
    reference_id: &str,
    description: Option<&str>,
) -> Result<CreditTransaction, StorageError> {
    let mut tx = self.pool.begin().await?;

    // Lock the row and get current balance atomically
    let account: CreditAccount = sqlx::query_as(
        r#"
        SELECT id, workspace_id, balance, credit_limit, currency, created_at, updated_at
        FROM credit_accounts
        WHERE workspace_id = $1
        FOR UPDATE
        "#,
    )
    .bind(workspace_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        // Create account if not exists (still within transaction)
        StorageError::NotFound("credit account not found".to_string())
    })?;

    let available = account.balance + account.credit_limit.unwrap_or(0);
    if available < amount {
        tx.rollback().await?;
        return Err(StorageError::Invalid("insufficient balance".to_string()));
    }

    // Now safe to deduct - row is locked
    let new_balance: i64 = sqlx::query_scalar(
        "UPDATE credit_accounts SET balance = balance - $1, updated_at = NOW() WHERE id = $2 RETURNING balance",
    )
    .bind(amount)
    .bind(&account.id)
    .fetch_one(&mut *tx)
    .await?;

    // ... create transaction record

    tx.commit().await?;
    // ...
}
```

## Alternative: Atomic Check-and-Deduct

```sql
UPDATE credit_accounts
SET balance = balance - $1, updated_at = NOW()
WHERE workspace_id = $2
  AND balance + COALESCE(credit_limit, 0) >= $1
RETURNING balance
```

If no rows returned, insufficient balance.

## Testing
- Concurrent charge requests should not exceed limit
- Stress test with many parallel requests
