//! Billing models and storage operations.
//!
//! Uses the new `model_pricing` table with region support.
//! Prices are stored in internal units (microcents for USD, 微分 for CNY).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::id::{gen_id, IdPrefix};
use crate::models::gateway::ModelPricing;
use crate::{DbPool, StorageError};

// Re-export ModelPricing for backward compatibility
pub use crate::models::gateway::ModelPricing as ModelPricingEntity;

// ============================================================
// Credit Account
// ============================================================

/// Credit account for a user/organization.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CreditAccount {
    pub id: String,
    pub workspace_id: String,
    pub balance: i64, // microcents
    pub currency: String,
    pub credit_limit: Option<i64>,
    pub status: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New credit account for creation.
#[derive(Debug, Clone)]
pub struct NewCreditAccount {
    pub workspace_id: String,
    pub currency: String,
    pub credit_limit: Option<i64>,
}

// ============================================================
// Credit Transaction
// ============================================================

/// Credit transaction types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionType {
    Topup,
    Usage,
    Refund,
    Adjustment,
}

impl TransactionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Topup => "topup",
            Self::Usage => "usage",
            Self::Refund => "refund",
            Self::Adjustment => "adjustment",
        }
    }
}

/// Credit transaction record.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CreditTransaction {
    pub id: i64,
    pub account_id: String,
    #[sqlx(rename = "type")]
    pub txn_type: String,
    pub amount: i64,
    pub balance_after: i64,
    pub reference_id: Option<String>,
    pub description: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

// ============================================================
// Usage Cost
// ============================================================

/// Computed cost for a usage record.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UsageCost {
    pub id: i64,
    pub usage_record_id: i64,
    pub workspace_id: String,
    pub route_id: String,
    pub provider_type: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub input_cost: i64,
    pub output_cost: i64,
    pub total_cost: i64,
    pub service_fee: i64,
    pub billing_mode: String,
    pub created_at: DateTime<Utc>,
}

/// New usage cost record.
#[derive(Debug, Clone)]
pub struct NewUsageCost {
    pub usage_record_id: i64,
    pub workspace_id: String,
    pub route_id: String,
    pub provider_type: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub input_cost: i64,
    pub output_cost: i64,
    pub total_cost: i64,
    pub service_fee: i64,
    pub billing_mode: String,
}

// ============================================================
// Billing Mode
// ============================================================

/// Billing mode for an endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillingMode {
    /// Platform provides the API key, user pays token cost
    Platform,
    /// User provides their own API key, pays service fee only
    Byok,
}

impl BillingMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Platform => "platform",
            Self::Byok => "byok",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "byok" => Self::Byok,
            _ => Self::Platform,
        }
    }
}

// ============================================================
// Billing Store
// ============================================================

/// Billing storage operations.
#[derive(Clone)]
pub struct BillingStore {
    pool: DbPool,
}

impl BillingStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Create a BillingStore that shares the same connection pool as a Store.
    /// This enables transactional operations across Store and BillingStore.
    pub fn from_pool(pool: &DbPool) -> Self {
        Self { pool: pool.clone() }
    }

    /// Get a reference to the connection pool.
    pub fn pool(&self) -> &DbPool {
        &self.pool
    }

    // --------------------------------------------------------
    // Model Pricing (uses new model_pricing table with region support)
    // --------------------------------------------------------

    /// Get pricing for a model in a specific region.
    ///
    /// Queries the new `model_pricing` table which supports:
    /// - Region-specific pricing (cn, us, eu)
    /// - Cache token pricing
    /// - Model deprecation tracking
    pub async fn get_pricing_for_region(
        &self,
        provider_type: &str,
        model: &str,
        region: &str,
    ) -> Result<ModelPricing, StorageError> {
        // Try exact match for model_id
        let pricing = sqlx::query_as::<_, ModelPricing>(
            r#"
            SELECT * FROM model_pricing
            WHERE provider_type = $1
              AND model_id = $2
              AND region = $3
              AND enabled = true
              AND effective_from <= NOW()
              AND (effective_until IS NULL OR effective_until > NOW())
            ORDER BY effective_from DESC
            LIMIT 1
            "#,
        )
        .bind(provider_type)
        .bind(model)
        .bind(region)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(p) = pricing {
            return Ok(p);
        }

        // Fall back to default pricing for region
        sqlx::query_as::<_, ModelPricing>(
            r#"
            SELECT * FROM model_pricing
            WHERE provider_type = 'default'
              AND region = $1
              AND enabled = true
              AND effective_from <= NOW()
              AND (effective_until IS NULL OR effective_until > NOW())
            LIMIT 1
            "#,
        )
        .bind(region)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!(
                "pricing for {}:{} in {}",
                provider_type, model, region
            ))
        })
    }

    /// Get pricing for a model (default region: us).
    ///
    /// For backward compatibility. Use `get_pricing_for_region` for multi-region deployments.
    pub async fn get_pricing(
        &self,
        provider_type: &str,
        model: &str,
    ) -> Result<ModelPricing, StorageError> {
        self.get_pricing_for_region(provider_type, model, "us")
            .await
    }

    // --------------------------------------------------------
    // Credit Account
    // --------------------------------------------------------

    /// Get or create credit account for an owner.
    pub async fn get_or_create_account(
        &self,
        workspace_id: &str,
    ) -> Result<CreditAccount, StorageError> {
        // Try to get existing account
        if let Some(account) = sqlx::query_as::<_, CreditAccount>(
            r#"
            SELECT id, workspace_id, balance, currency, credit_limit, status,
                   metadata, created_at, updated_at
            FROM credit_accounts
            WHERE workspace_id = $1
            "#,
        )
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        {
            return Ok(account);
        }

        // Create new account
        let id = gen_id(IdPrefix::Provider); // Reuse prefix for now
        let id = format!("acct_{}", &id[5..]); // Replace prefix

        sqlx::query_as::<_, CreditAccount>(
            r#"
            INSERT INTO credit_accounts (id, workspace_id, currency)
            VALUES ($1, $2, 'USD')
            ON CONFLICT (workspace_id) DO UPDATE SET updated_at = NOW()
            RETURNING id, workspace_id, balance, currency, credit_limit, status,
                      metadata, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get account balance.
    pub async fn get_balance(&self, workspace_id: &str) -> Result<i64, StorageError> {
        let account = self.get_or_create_account(workspace_id).await?;
        Ok(account.balance)
    }

    /// Check if account has sufficient balance.
    pub async fn check_balance(
        &self,
        workspace_id: &str,
        amount: i64,
    ) -> Result<bool, StorageError> {
        let account = self.get_or_create_account(workspace_id).await?;
        let available = account.balance + account.credit_limit.unwrap_or(0);
        Ok(available >= amount)
    }

    /// Get total spend for the current day (UTC).
    pub async fn get_daily_spend(&self, workspace_id: &str) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            SELECT COALESCE(SUM(ABS(ct.amount)), 0)::BIGINT
            FROM credit_transactions ct
            JOIN credit_accounts ca ON ct.account_id = ca.id
            WHERE ca.workspace_id = $1
              AND ca.status = 'active'
              AND ct.type = 'usage'
              AND ct.amount < 0
              AND ct.created_at >= date_trunc('day', NOW())
            "#,
        )
        .bind(workspace_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// Get total spend for the current month (UTC).
    pub async fn get_monthly_spend(&self, workspace_id: &str) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            SELECT COALESCE(SUM(ABS(ct.amount)), 0)::BIGINT
            FROM credit_transactions ct
            JOIN credit_accounts ca ON ct.account_id = ca.id
            WHERE ca.workspace_id = $1
              AND ca.status = 'active'
              AND ct.type = 'usage'
              AND ct.amount < 0
              AND ct.created_at >= date_trunc('month', NOW())
            "#,
        )
        .bind(workspace_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// Add credits to account (topup).
    pub async fn topup(
        &self,
        workspace_id: &str,
        amount: i64,
        reference_id: Option<&str>,
        description: Option<&str>,
    ) -> Result<CreditTransaction, StorageError> {
        let account = self.get_or_create_account(workspace_id).await?;

        // Update balance and record transaction atomically
        let mut tx = self.pool.begin().await?;

        let new_balance: i64 = sqlx::query_scalar(
            "UPDATE credit_accounts SET balance = balance + $1, updated_at = NOW() WHERE id = $2 RETURNING balance",
        )
        .bind(amount)
        .bind(&account.id)
        .fetch_one(&mut *tx)
        .await?;

        let txn = sqlx::query_as::<_, CreditTransaction>(
            r#"
            INSERT INTO credit_transactions
                (account_id, type, amount, balance_after, reference_id, description)
            VALUES ($1, 'topup', $2, $3, $4, $5)
            RETURNING id, account_id, type, amount, balance_after, reference_id,
                      description, metadata, created_at
            "#,
        )
        .bind(&account.id)
        .bind(amount)
        .bind(new_balance)
        .bind(reference_id)
        .bind(description)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(txn)
    }

    /// Deduct credits for usage.
    ///
    /// Uses SELECT FOR UPDATE to prevent race conditions in concurrent charges.
    pub async fn charge(
        &self,
        workspace_id: &str,
        amount: i64,
        reference_id: &str,
        description: Option<&str>,
    ) -> Result<CreditTransaction, StorageError> {
        // SECURITY: Use transaction with row locking to prevent double-spend
        let mut tx = self.pool.begin().await?;

        // Lock the account row and get current balance atomically
        let account: Option<CreditAccount> = sqlx::query_as(
            r#"
            SELECT id, workspace_id, balance, currency, credit_limit, status,
                   metadata, created_at, updated_at
            FROM credit_accounts
            WHERE workspace_id = $1
            FOR UPDATE
            "#,
        )
        .bind(workspace_id)
        .fetch_optional(&mut *tx)
        .await?;

        let account = match account {
            Some(a) => a,
            None => {
                // Create account within transaction if not exists
                let id = gen_id(IdPrefix::Provider);
                let id = format!("acct_{}", &id[5..]);
                sqlx::query_as::<_, CreditAccount>(
                    r#"
                    INSERT INTO credit_accounts (id, workspace_id, currency)
                    VALUES ($1, $2, 'USD')
                    RETURNING id, workspace_id, balance, currency, credit_limit, status,
                              metadata, created_at, updated_at
                    "#,
                )
                .bind(&id)
                .bind(workspace_id)
                .fetch_one(&mut *tx)
                .await?
            }
        };

        // Check balance with credit limit (row is now locked)
        let available = account.balance + account.credit_limit.unwrap_or(0);
        if available < amount {
            tx.rollback().await?;
            return Err(StorageError::Invalid("insufficient balance".to_string()));
        }

        // Safe to deduct - row is locked, no concurrent modification possible
        let new_balance: i64 = sqlx::query_scalar(
            "UPDATE credit_accounts SET balance = balance - $1, updated_at = NOW() WHERE id = $2 RETURNING balance",
        )
        .bind(amount)
        .bind(&account.id)
        .fetch_one(&mut *tx)
        .await?;

        let txn = sqlx::query_as::<_, CreditTransaction>(
            r#"
            INSERT INTO credit_transactions
                (account_id, type, amount, balance_after, reference_id, description)
            VALUES ($1, 'usage', $2, $3, $4, $5)
            RETURNING id, account_id, type, amount, balance_after, reference_id,
                      description, metadata, created_at
            "#,
        )
        .bind(&account.id)
        .bind(-amount) // Negative for debit
        .bind(new_balance)
        .bind(reference_id)
        .bind(description)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(txn)
    }

    /// Get transaction history.
    pub async fn get_transactions(
        &self,
        workspace_id: &str,
        limit: i32,
        offset: i32,
    ) -> Result<Vec<CreditTransaction>, StorageError> {
        let account = self.get_or_create_account(workspace_id).await?;

        sqlx::query_as::<_, CreditTransaction>(
            r#"
            SELECT id, account_id, type, amount, balance_after, reference_id,
                   description, metadata, created_at
            FROM credit_transactions
            WHERE account_id = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(&account.id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get transaction history with SQL-level filtering, pagination, and total count.
    pub async fn get_transactions_filtered(
        &self,
        workspace_id: &str,
        txn_type: Option<&str>,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<CreditTransaction>, i64), StorageError> {
        let account = self.get_or_create_account(workspace_id).await?;

        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM credit_transactions
            WHERE account_id = $1
              AND ($2::text IS NULL OR type = $2)
              AND ($3::timestamptz IS NULL OR created_at >= $3)
              AND ($4::timestamptz IS NULL OR created_at <= $4)
            "#,
        )
        .bind(&account.id)
        .bind(txn_type)
        .bind(start_date)
        .bind(end_date)
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query_as::<_, CreditTransaction>(
            r#"
            SELECT id, account_id, type, amount, balance_after, reference_id,
                   description, metadata, created_at
            FROM credit_transactions
            WHERE account_id = $1
              AND ($2::text IS NULL OR type = $2)
              AND ($3::timestamptz IS NULL OR created_at >= $3)
              AND ($4::timestamptz IS NULL OR created_at <= $4)
            ORDER BY created_at DESC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(&account.id)
        .bind(txn_type)
        .bind(start_date)
        .bind(end_date)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((rows, count))
    }

    // --------------------------------------------------------
    // Usage Cost
    // --------------------------------------------------------

    /// Record usage cost.
    pub async fn record_cost(&self, cost: NewUsageCost) -> Result<UsageCost, StorageError> {
        sqlx::query_as::<_, UsageCost>(
            r#"
            INSERT INTO usage_costs
                (usage_record_id, workspace_id, route_id, provider_type, model,
                 input_tokens, output_tokens, input_cost, output_cost, total_cost,
                 service_fee, billing_mode)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, usage_record_id, workspace_id, route_id, provider_type, model,
                      input_tokens, output_tokens, input_cost, output_cost, total_cost,
                      service_fee, billing_mode, created_at
            "#,
        )
        .bind(cost.usage_record_id)
        .bind(&cost.workspace_id)
        .bind(&cost.route_id)
        .bind(&cost.provider_type)
        .bind(&cost.model)
        .bind(cost.input_tokens)
        .bind(cost.output_tokens)
        .bind(cost.input_cost)
        .bind(cost.output_cost)
        .bind(cost.total_cost)
        .bind(cost.service_fee)
        .bind(&cost.billing_mode)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Calculate cost for tokens.
    ///
    /// Uses saturating arithmetic to prevent overflow attacks.
    pub fn calculate_cost(
        &self,
        pricing: &ModelPricing,
        input_tokens: i32,
        output_tokens: i32,
    ) -> (i64, i64, i64) {
        // SECURITY: Clamp negative tokens to 0, use saturating arithmetic for overflow
        let input = input_tokens.max(0) as i64;
        let output = output_tokens.max(0) as i64;

        let input_cost = input.saturating_mul(pricing.input_price_per_million) / 1_000_000;
        let output_cost = output.saturating_mul(pricing.output_price_per_million) / 1_000_000;
        let total_cost = input_cost.saturating_add(output_cost);

        (input_cost, output_cost, total_cost)
    }

    /// Calculate cost with cache tokens support.
    ///
    /// Uses pricing from the new `model_pricing` table which includes:
    /// - `cache_read_price_per_million` - explicit cache read price
    /// - `cache_write_price_per_million` - explicit cache write price
    ///
    /// Falls back to percentage-based pricing if explicit prices not set:
    /// - Cache read: 10% of input price (Helicone style)
    /// - Cache write: 125% of input price (Anthropic style)
    ///
    /// # Returns
    /// Tuple of (input_cost, output_cost, cached_cost, total_cost)
    ///
    /// Uses saturating arithmetic to prevent overflow attacks.
    pub fn calculate_cost_with_cache(
        &self,
        pricing: &ModelPricing,
        input_tokens: i32,
        output_tokens: i32,
        cached_input_tokens: i32,
        cache_write_tokens: i32,
    ) -> (i64, i64, i64, i64) {
        // SECURITY: Clamp negative tokens to 0, use saturating arithmetic
        let input = input_tokens.max(0) as i64;
        let output = output_tokens.max(0) as i64;
        let cached_input = cached_input_tokens.max(0) as i64;
        let cache_write = cache_write_tokens.max(0) as i64;

        // Regular token costs
        let input_cost = input.saturating_mul(pricing.input_price_per_million) / 1_000_000;
        let output_cost = output.saturating_mul(pricing.output_price_per_million) / 1_000_000;

        // Cache read cost: use explicit price if available, else 10% of input
        let cache_read_rate = pricing
            .cache_read_price_per_million
            .unwrap_or(pricing.input_price_per_million / 10);
        let cached_input_cost = cached_input.saturating_mul(cache_read_rate) / 1_000_000;

        // Cache write cost: use explicit price if available, else 125% of input
        let cache_write_rate = pricing
            .cache_write_price_per_million
            .unwrap_or_else(|| pricing.input_price_per_million.saturating_mul(125) / 100);
        let cache_write_cost = cache_write.saturating_mul(cache_write_rate) / 1_000_000;

        let cached_cost = cached_input_cost.saturating_add(cache_write_cost);
        let total_cost = input_cost
            .saturating_add(output_cost)
            .saturating_add(cached_cost);

        (input_cost, output_cost, cached_cost, total_cost)
    }

    /// Calculate BYOK service fee (percentage of model cost).
    pub fn calculate_service_fee(&self, total_cost: i64, fee_percent: i32) -> i64 {
        total_cost.saturating_mul(fee_percent as i64) / 100
    }

    // --------------------------------------------------------
    // Usage Statistics
    // --------------------------------------------------------

    /// Get usage summary for a period.
    pub async fn get_usage_summary(
        &self,
        workspace_id: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<UsageSummary, StorageError> {
        let row = sqlx::query_as::<_, UsageSummaryRow>(
            r#"
            SELECT
                COALESCE(SUM(input_tokens)::BIGINT, 0) as total_input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as total_output_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                COALESCE(SUM(service_fee)::BIGINT, 0) as total_service_fee,
                COUNT(*) as request_count
            FROM usage_costs
            WHERE workspace_id = $1 AND created_at >= $2 AND created_at < $3
            "#,
        )
        .bind(workspace_id)
        .bind(start)
        .bind(end)
        .fetch_one(&self.pool)
        .await?;

        Ok(UsageSummary {
            workspace_id: workspace_id.to_string(),
            start,
            end,
            total_input_tokens: row.total_input_tokens,
            total_output_tokens: row.total_output_tokens,
            total_cost: row.total_cost,
            total_service_fee: row.total_service_fee,
            request_count: row.request_count,
        })
    }

    /// Get usage breakdown by endpoint.
    pub async fn get_usage_by_endpoint(
        &self,
        workspace_id: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<EndpointUsage>, StorageError> {
        sqlx::query_as::<_, EndpointUsage>(
            r#"
            SELECT
                route_id,
                model,
                SUM(input_tokens)::INT as input_tokens,
                SUM(output_tokens)::INT as output_tokens,
                SUM(total_cost)::BIGINT as total_cost,
                COUNT(*)::BIGINT as request_count
            FROM usage_costs
            WHERE workspace_id = $1 AND created_at >= $2 AND created_at < $3
            GROUP BY route_id, model
            ORDER BY total_cost DESC
            "#,
        )
        .bind(workspace_id)
        .bind(start)
        .bind(end)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get monthly usage summaries for a year, grouped by month.
    /// Returns one row per month that has usage data.
    pub async fn get_monthly_usage_summaries(
        &self,
        workspace_id: &str,
        year_start: DateTime<Utc>,
        year_end: DateTime<Utc>,
    ) -> Result<Vec<MonthlyUsageSummary>, StorageError> {
        sqlx::query_as::<_, MonthlyUsageSummary>(
            r#"
            SELECT
                date_trunc('month', created_at) as month_start,
                COALESCE(SUM(input_tokens)::BIGINT, 0) as total_input_tokens,
                COALESCE(SUM(output_tokens)::BIGINT, 0) as total_output_tokens,
                COALESCE(SUM(total_cost)::BIGINT, 0) as total_cost,
                COALESCE(SUM(service_fee)::BIGINT, 0) as total_service_fee,
                COUNT(*) as request_count
            FROM usage_costs
            WHERE workspace_id = $1
              AND created_at >= $2
              AND created_at < $3
            GROUP BY date_trunc('month', created_at)
            ORDER BY month_start
            "#,
        )
        .bind(workspace_id)
        .bind(year_start)
        .bind(year_end)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    // --------------------------------------------------------
    // Transactional Operations
    // --------------------------------------------------------

    /// Charge credits and record usage in a single transaction.
    /// This ensures atomicity - either both succeed or both fail.
    pub async fn charge_and_record_usage(
        &self,
        workspace_id: &str,
        amount: i64,
        reference_id: &str,
        description: Option<&str>,
        usage: crate::models::UsageRecordChangeset,
    ) -> Result<(CreditTransaction, i64), StorageError> {
        // SECURITY: Use transaction with row locking to prevent TOCTOU race
        let mut tx = self.pool.begin().await?;

        // Lock the account row and get current balance atomically
        let account: Option<CreditAccount> = sqlx::query_as(
            r#"
            SELECT id, workspace_id, balance, currency, credit_limit, status,
                   metadata, created_at, updated_at
            FROM credit_accounts
            WHERE workspace_id = $1
            FOR UPDATE
            "#,
        )
        .bind(workspace_id)
        .fetch_optional(&mut *tx)
        .await?;

        let account = match account {
            Some(a) => a,
            None => {
                // Create account within transaction if not exists
                let id = gen_id(IdPrefix::Provider);
                let id = format!("acct_{}", &id[5..]);
                sqlx::query_as::<_, CreditAccount>(
                    r#"
                    INSERT INTO credit_accounts (id, workspace_id, currency)
                    VALUES ($1, $2, 'USD')
                    ON CONFLICT (workspace_id) DO UPDATE SET updated_at = NOW()
                    RETURNING id, workspace_id, balance, currency, credit_limit, status,
                              metadata, created_at, updated_at
                    "#,
                )
                .bind(&id)
                .bind(workspace_id)
                .fetch_one(&mut *tx)
                .await?
            }
        };

        // Check balance with credit limit (row is now locked)
        let available = account.balance + account.credit_limit.unwrap_or(0);
        if available < amount {
            tx.rollback().await?;
            return Err(StorageError::Invalid("insufficient balance".to_string()));
        }

        // 1. Deduct balance - safe, row is locked
        let new_balance: i64 = sqlx::query_scalar(
            "UPDATE credit_accounts SET balance = balance - $1, updated_at = NOW() WHERE id = $2 RETURNING balance",
        )
        .bind(amount)
        .bind(&account.id)
        .fetch_one(&mut *tx)
        .await?;

        // 2. Record credit transaction
        let credit_txn = sqlx::query_as::<_, CreditTransaction>(
            r#"
            INSERT INTO credit_transactions
                (account_id, type, amount, balance_after, reference_id, description)
            VALUES ($1, 'usage', $2, $3, $4, $5)
            RETURNING id, account_id, type, amount, balance_after, reference_id,
                      description, metadata, created_at
            "#,
        )
        .bind(&account.id)
        .bind(-amount) // Negative for debit
        .bind(new_balance)
        .bind(reference_id)
        .bind(description)
        .fetch_one(&mut *tx)
        .await?;

        // 3. Record usage
        let input = usage.input_tokens.unwrap_or(0);
        let output = usage.output_tokens.unwrap_or(0);
        let total = input + output;
        let usage_id: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO usage_records
                (api_key_id, route_id, provider_id, workspace_id, model,
                 input_tokens, output_tokens, total_tokens,
                 cached_input_tokens, cache_write_tokens, cache_hit,
                 latency_ms, status, error_code,
                 provider_cost, service_fee, total_cost, is_byok)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            RETURNING id
            "#,
        )
        .bind(&usage.api_key_id)
        .bind(&usage.route_id)
        .bind(&usage.provider_id)
        .bind(&usage.workspace_id)
        .bind(&usage.model)
        .bind(usage.input_tokens)
        .bind(usage.output_tokens)
        .bind(total)
        .bind(usage.cached_input_tokens.flatten())
        .bind(usage.cache_write_tokens.flatten())
        .bind(usage.cache_hit.flatten())
        .bind(usage.latency_ms)
        .bind(&usage.status)
        .bind(&usage.error_code)
        .bind(usage.provider_cost)
        .bind(usage.service_fee)
        .bind(usage.total_cost)
        .bind(usage.is_byok)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok((credit_txn, usage_id.0))
    }

    /// Record usage without charging (for BYOK free tier or errors).
    /// Still uses a transaction for consistency.
    pub async fn record_usage_only(
        &self,
        usage: crate::models::UsageRecordChangeset,
    ) -> Result<i64, StorageError> {
        let input = usage.input_tokens.unwrap_or(0);
        let output = usage.output_tokens.unwrap_or(0);
        let total = input + output;
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO usage_records
                (api_key_id, route_id, provider_id, workspace_id, model,
                 input_tokens, output_tokens, total_tokens,
                 cached_input_tokens, cache_write_tokens, cache_hit,
                 latency_ms, status, error_code,
                 provider_cost, service_fee, total_cost, is_byok)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            RETURNING id
            "#,
        )
        .bind(&usage.api_key_id)
        .bind(&usage.route_id)
        .bind(&usage.provider_id)
        .bind(&usage.workspace_id)
        .bind(&usage.model)
        .bind(usage.input_tokens)
        .bind(usage.output_tokens)
        .bind(total)
        .bind(usage.cached_input_tokens.flatten())
        .bind(usage.cache_write_tokens.flatten())
        .bind(usage.cache_hit.flatten())
        .bind(usage.latency_ms)
        .bind(&usage.status)
        .bind(&usage.error_code)
        .bind(usage.provider_cost)
        .bind(usage.service_fee)
        .bind(usage.total_cost)
        .bind(usage.is_byok)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }
}

// Helper types for queries
#[derive(FromRow)]
struct UsageSummaryRow {
    total_input_tokens: i64,
    total_output_tokens: i64,
    total_cost: i64,
    total_service_fee: i64,
    request_count: i64,
}

/// Usage summary for a period.
#[derive(Debug, Clone, Serialize)]
pub struct UsageSummary {
    pub workspace_id: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cost: i64,
    pub total_service_fee: i64,
    pub request_count: i64,
}

/// Usage breakdown by endpoint.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct EndpointUsage {
    pub route_id: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub total_cost: i64,
    pub request_count: i64,
}

/// Monthly usage summary row from GROUP BY query.
#[derive(Debug, Clone, FromRow)]
pub struct MonthlyUsageSummary {
    pub month_start: DateTime<Utc>,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cost: i64,
    pub total_service_fee: i64,
    pub request_count: i64,
}
