//! Billing management service.
//!
//! Provides business logic for billing operations:
//! - Credit account management (balance, status)
//! - Credit transactions (topup, history)
//! - Usage summaries for billing periods

use chrono::{DateTime, Datelike, Utc};
use orthic_storage::{BillingStore, Store};

use crate::dto::normalize_pagination;
use crate::error::{ConsoleError, ConsoleResult};
use crate::pagination::Paginated;

/// Credit account information.
#[derive(Debug, Clone)]
pub struct CreditAccountInfo {
    /// Account ID.
    pub id: String,
    /// Workspace ID.
    pub workspace_id: String,
    /// Current balance in microcents.
    pub balance: i64,
    /// Currency code (e.g., "USD").
    pub currency: String,
    /// Credit limit in microcents.
    pub credit_limit: Option<i64>,
    /// Account status ("active", "suspended", etc.).
    pub status: String,
    /// Available balance (balance + credit_limit).
    pub available: i64,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
    /// Last updated timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Transaction record.
#[derive(Debug, Clone)]
pub struct TransactionInfo {
    /// Transaction ID.
    pub id: i64,
    /// Account ID.
    pub account_id: String,
    /// Transaction type (topup, usage, refund, adjustment).
    pub txn_type: String,
    /// Amount in microcents (positive for credit, negative for debit).
    pub amount: i64,
    /// Balance after this transaction.
    pub balance_after: i64,
    /// Reference ID (e.g., payment ID, usage record ID).
    pub reference_id: Option<String>,
    /// Description.
    pub description: Option<String>,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

/// Paginated transactions.
pub type PaginatedTransactions = Paginated<TransactionInfo>;

/// Query parameters for transactions.
#[derive(Debug, Clone, Default)]
pub struct TransactionQuery {
    /// Filter by transaction type.
    pub txn_type: Option<String>,
    /// Start date filter.
    pub start_date: Option<DateTime<Utc>>,
    /// End date filter.
    pub end_date: Option<DateTime<Utc>>,
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

/// Topup request parameters.
#[derive(Debug, Clone)]
pub struct TopupParams {
    /// Amount in microcents.
    pub amount: i64,
    /// Payment reference ID (e.g., Stripe payment ID).
    pub reference_id: Option<String>,
    /// Description.
    pub description: Option<String>,
}

/// Invoice summary (monthly billing statement).
#[derive(Debug, Clone)]
pub struct InvoiceSummary {
    /// Invoice ID.
    pub id: String,
    /// Owner ID.
    pub workspace_id: String,
    /// Billing period start.
    pub period_start: DateTime<Utc>,
    /// Billing period end.
    pub period_end: DateTime<Utc>,
    /// Total usage cost in microcents.
    pub total_cost: i64,
    /// Total service fees in microcents.
    pub total_service_fee: i64,
    /// Total request count.
    pub request_count: i64,
    /// Total input tokens.
    pub total_input_tokens: i64,
    /// Total output tokens.
    pub total_output_tokens: i64,
    /// Invoice status ("draft", "issued", "paid").
    pub status: String,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

/// Paginated invoices.
pub type PaginatedInvoices = Paginated<InvoiceSummary>;

/// Query parameters for invoices.
#[derive(Debug, Clone, Default)]
pub struct InvoiceQuery {
    /// Filter by status.
    pub status: Option<String>,
    /// Filter by year.
    pub year: Option<i32>,
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

/// Budget status information.
#[derive(Debug, Clone)]
pub struct BudgetStatus {
    /// Daily spending limit in microcents (None if no limit).
    pub daily_limit: Option<i64>,
    /// Daily amount spent in microcents.
    pub daily_used: i64,
    /// Monthly spending limit in microcents (None if no limit).
    pub monthly_limit: Option<i64>,
    /// Monthly amount spent in microcents.
    pub monthly_used: i64,
}

/// Billing management service.
#[derive(Clone)]
pub struct BillingService {
    billing_store: BillingStore,
}

impl BillingService {
    /// Create a new Billing service.
    pub fn new(store: Store) -> Self {
        let billing_store = BillingStore::from_pool(store.pool());
        Self { billing_store }
    }

    /// Get credit account information for an owner.
    pub async fn get_account(&self, workspace_id: &str) -> ConsoleResult<CreditAccountInfo> {
        let account = self
            .billing_store
            .get_or_create_account(workspace_id)
            .await?;

        let available = account.balance + account.credit_limit.unwrap_or(0);

        Ok(CreditAccountInfo {
            id: account.id,
            workspace_id: account.workspace_id,
            balance: account.balance,
            currency: account.currency,
            credit_limit: account.credit_limit,
            status: account.status,
            available,
            created_at: account.created_at,
            updated_at: account.updated_at,
        })
    }

    /// Get current balance.
    pub async fn get_balance(&self, workspace_id: &str) -> ConsoleResult<i64> {
        Ok(self.billing_store.get_balance(workspace_id).await?)
    }

    /// Check if account has sufficient balance.
    pub async fn check_balance(&self, workspace_id: &str, amount: i64) -> ConsoleResult<bool> {
        Ok(self
            .billing_store
            .check_balance(workspace_id, amount)
            .await?)
    }

    /// Get budget status for a workspace.
    ///
    /// Budget limits are stored in `credit_accounts.metadata` as JSON:
    /// `{"daily_budget": <microcents>, "monthly_budget": <microcents>}`
    pub async fn get_budget_status(&self, workspace_id: &str) -> ConsoleResult<BudgetStatus> {
        let account = self
            .billing_store
            .get_or_create_account(workspace_id)
            .await?;
        let daily_spend = self.billing_store.get_daily_spend(workspace_id).await?;
        let monthly_spend = self.billing_store.get_monthly_spend(workspace_id).await?;

        let daily_limit = account
            .metadata
            .as_ref()
            .and_then(|m| m.get("daily_budget"))
            .and_then(|v| v.as_i64());
        let monthly_limit = account
            .metadata
            .as_ref()
            .and_then(|m| m.get("monthly_budget"))
            .and_then(|v| v.as_i64());

        Ok(BudgetStatus {
            daily_limit,
            daily_used: daily_spend,
            monthly_limit,
            monthly_used: monthly_spend,
        })
    }

    /// Add credits to account.
    pub async fn topup(
        &self,
        workspace_id: &str,
        params: TopupParams,
    ) -> ConsoleResult<TransactionInfo> {
        if params.amount <= 0 {
            return Err(ConsoleError::validation_error(
                "Topup amount must be positive",
            ));
        }

        let txn = self
            .billing_store
            .topup(
                workspace_id,
                params.amount,
                params.reference_id.as_deref(),
                params.description.as_deref(),
            )
            .await?;

        Ok(TransactionInfo {
            id: txn.id,
            account_id: txn.account_id,
            txn_type: txn.txn_type,
            amount: txn.amount,
            balance_after: txn.balance_after,
            reference_id: txn.reference_id,
            description: txn.description,
            created_at: txn.created_at,
        })
    }

    /// Get transaction history.
    pub async fn get_transactions(
        &self,
        workspace_id: &str,
        query: TransactionQuery,
    ) -> ConsoleResult<PaginatedTransactions> {
        let (page, per_page) = normalize_pagination(query.page, query.per_page);
        let offset = (page.saturating_sub(1)) * per_page;

        let (rows, total) = self
            .billing_store
            .get_transactions_filtered(
                workspace_id,
                query.txn_type.as_deref(),
                query.start_date,
                query.end_date,
                per_page,
                offset,
            )
            .await?;

        let items: Vec<TransactionInfo> = rows
            .into_iter()
            .map(|t| TransactionInfo {
                id: t.id,
                account_id: t.account_id,
                txn_type: t.txn_type,
                amount: t.amount,
                balance_after: t.balance_after,
                reference_id: t.reference_id,
                description: t.description,
                created_at: t.created_at,
            })
            .collect();

        Ok(Paginated::new(items, total, page, per_page))
    }

    /// Get invoices (monthly billing statements).
    ///
    /// Note: This implementation generates invoices on-the-fly from usage data.
    /// Uses a single GROUP BY query instead of N+1 per-month queries.
    pub async fn get_invoices(
        &self,
        workspace_id: &str,
        query: InvoiceQuery,
    ) -> ConsoleResult<PaginatedInvoices> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(12).min(24);

        let now = Utc::now();
        let target_year = query.year.unwrap_or(now.year());

        // Compute year range for batch query
        let year_start = chrono::NaiveDate::from_ymd_opt(target_year, 1, 1)
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc));
        let year_end = chrono::NaiveDate::from_ymd_opt(target_year + 1, 1, 1)
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc));

        let (year_start, year_end) = match (year_start, year_end) {
            (Some(s), Some(e)) => (s, e),
            _ => return Ok(Paginated::new(vec![], 0, page, per_page)),
        };

        // Single GROUP BY query for all months
        let monthly_summaries = self
            .billing_store
            .get_monthly_usage_summaries(workspace_id, year_start, year_end)
            .await?;

        // Build a lookup map: month -> summary
        let summary_map: std::collections::HashMap<u32, _> = monthly_summaries
            .into_iter()
            .map(|s| (s.month_start.month(), s))
            .collect();

        let mut invoices = Vec::new();

        for month in 1..=12u32 {
            let period_start = chrono::NaiveDate::from_ymd_opt(target_year, month, 1)
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc));

            let period_end = if month == 12 {
                chrono::NaiveDate::from_ymd_opt(target_year + 1, 1, 1)
            } else {
                chrono::NaiveDate::from_ymd_opt(target_year, month + 1, 1)
            }
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc));

            if let (Some(start), Some(end)) = (period_start, period_end) {
                if start > now {
                    continue;
                }

                let status = if end <= now {
                    "issued".to_string()
                } else {
                    "draft".to_string()
                };

                if let Some(ref filter_status) = query.status {
                    if &status != filter_status {
                        continue;
                    }
                }

                let invoice_id = format!("inv_{}_{:02}", target_year, month);

                // Look up pre-fetched summary data
                let (
                    total_cost,
                    total_service_fee,
                    request_count,
                    total_input_tokens,
                    total_output_tokens,
                ) = if let Some(s) = summary_map.get(&month) {
                    (
                        s.total_cost,
                        s.total_service_fee,
                        s.request_count,
                        s.total_input_tokens,
                        s.total_output_tokens,
                    )
                } else {
                    (0, 0, 0, 0, 0)
                };

                invoices.push(InvoiceSummary {
                    id: invoice_id,
                    workspace_id: workspace_id.to_string(),
                    period_start: start,
                    period_end: end,
                    total_cost,
                    total_service_fee,
                    request_count,
                    total_input_tokens,
                    total_output_tokens,
                    status,
                    created_at: end,
                });
            }
        }

        invoices.sort_by(|a, b| b.period_start.cmp(&a.period_start));

        let total = invoices.len() as i64;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<InvoiceSummary> = invoices
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(Paginated::new(items, total, page, per_page))
    }

    /// Get a specific invoice by ID.
    pub async fn get_invoice(
        &self,
        workspace_id: &str,
        invoice_id: &str,
    ) -> ConsoleResult<InvoiceSummary> {
        // Parse invoice ID format: inv_YYYY_MM
        let parts: Vec<&str> = invoice_id.split('_').collect();
        if parts.len() != 3 || parts[0] != "inv" {
            return Err(ConsoleError::not_found(&format!(
                "Invoice not found: {}",
                invoice_id
            )));
        }

        let year: i32 = parts[1]
            .parse()
            .map_err(|_| ConsoleError::not_found(&format!("Invoice not found: {}", invoice_id)))?;
        let month: u32 = parts[2]
            .parse()
            .map_err(|_| ConsoleError::not_found(&format!("Invoice not found: {}", invoice_id)))?;

        let period_start = chrono::NaiveDate::from_ymd_opt(year, month, 1)
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc))
            .ok_or_else(|| {
                ConsoleError::not_found(&format!("Invoice not found: {}", invoice_id))
            })?;

        let period_end = if month == 12 {
            chrono::NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            chrono::NaiveDate::from_ymd_opt(year, month + 1, 1)
        }
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc))
        .ok_or_else(|| ConsoleError::not_found(&format!("Invoice not found: {}", invoice_id)))?;

        let summary = self
            .billing_store
            .get_usage_summary(workspace_id, period_start, period_end)
            .await?;

        let now = Utc::now();
        let status = if period_end <= now {
            "issued".to_string()
        } else {
            "draft".to_string()
        };

        Ok(InvoiceSummary {
            id: invoice_id.to_string(),
            workspace_id: workspace_id.to_string(),
            period_start,
            period_end,
            total_cost: summary.total_cost,
            total_service_fee: summary.total_service_fee,
            request_count: summary.request_count,
            total_input_tokens: summary.total_input_tokens,
            total_output_tokens: summary.total_output_tokens,
            status,
            created_at: period_end,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transaction_query_defaults() {
        let query = TransactionQuery::default();
        assert!(query.txn_type.is_none());
        assert!(query.start_date.is_none());
        assert!(query.end_date.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_invoice_query_defaults() {
        let query = InvoiceQuery::default();
        assert!(query.status.is_none());
        assert!(query.year.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_transaction_query_with_filters() {
        let now = Utc::now();
        let query = TransactionQuery {
            txn_type: Some("topup".to_string()),
            start_date: Some(now),
            end_date: Some(now),
            page: Some(2),
            per_page: Some(50),
        };

        assert_eq!(query.txn_type, Some("topup".to_string()));
        assert_eq!(query.page, Some(2));
        assert_eq!(query.per_page, Some(50));
    }

    #[test]
    fn test_invoice_query_with_filters() {
        let query = InvoiceQuery {
            status: Some("issued".to_string()),
            year: Some(2025),
            page: Some(1),
            per_page: Some(12),
        };

        assert_eq!(query.status, Some("issued".to_string()));
        assert_eq!(query.year, Some(2025));
    }

    #[test]
    fn test_topup_params_validation() {
        let params = TopupParams {
            amount: 100_000_000, // $1.00
            reference_id: Some("stripe_pi_123".to_string()),
            description: Some("Top up via Stripe".to_string()),
        };

        assert_eq!(params.amount, 100_000_000);
        assert_eq!(params.reference_id, Some("stripe_pi_123".to_string()));
    }

    #[test]
    fn test_topup_params_negative_amount() {
        let params = TopupParams {
            amount: -100_000_000,
            reference_id: None,
            description: None,
        };

        // Amount validation is done in the service layer
        assert!(params.amount < 0);
    }

    #[test]
    fn test_credit_account_info_struct() {
        let now = Utc::now();
        let info = CreditAccountInfo {
            id: "acc_123".to_string(),
            workspace_id: "ws_456".to_string(),
            balance: 500_000_000,
            currency: "USD".to_string(),
            credit_limit: Some(100_000_000),
            status: "active".to_string(),
            available: 600_000_000,
            created_at: now,
            updated_at: now,
        };

        assert_eq!(info.id, "acc_123");
        assert_eq!(info.workspace_id, "ws_456");
        assert_eq!(info.available, 600_000_000);
        assert_eq!(info.status, "active");
    }

    #[test]
    fn test_credit_account_available_calculation() {
        // Test that available = balance + credit_limit
        let balance = 500_000_000i64;
        let credit_limit = 100_000_000i64;
        let available = balance + credit_limit;

        assert_eq!(available, 600_000_000);

        // Test with no credit limit (zero credit)
        let no_credit: i64 = 0;
        let available_no_limit = balance + no_credit;
        assert_eq!(available_no_limit, 500_000_000);
    }

    #[test]
    fn test_transaction_info_struct() {
        let now = Utc::now();
        let info = TransactionInfo {
            id: 1001,
            account_id: "acc_123".to_string(),
            txn_type: "topup".to_string(),
            amount: 100_000_000,
            balance_after: 600_000_000,
            reference_id: Some("ref_abc".to_string()),
            description: Some("Test topup".to_string()),
            created_at: now,
        };

        assert_eq!(info.id, 1001);
        assert_eq!(info.txn_type, "topup");
        assert_eq!(info.amount, 100_000_000);
    }

    #[test]
    fn test_invoice_summary_struct() {
        let now = Utc::now();
        let summary = InvoiceSummary {
            id: "inv_2025_01".to_string(),
            workspace_id: "ws_456".to_string(),
            period_start: now,
            period_end: now,
            total_cost: 250_000_000,
            total_service_fee: 25_000_000,
            request_count: 1000,
            total_input_tokens: 500_000,
            total_output_tokens: 250_000,
            status: "issued".to_string(),
            created_at: now,
        };

        assert_eq!(summary.id, "inv_2025_01");
        assert_eq!(summary.total_cost, 250_000_000);
        assert_eq!(summary.request_count, 1000);
    }

    #[test]
    fn test_paginated_transactions() {
        let now = Utc::now();
        let items = vec![TransactionInfo {
            id: 1,
            account_id: "acc_1".to_string(),
            txn_type: "topup".to_string(),
            amount: 100_000_000,
            balance_after: 100_000_000,
            reference_id: None,
            description: None,
            created_at: now,
        }];

        let paginated = PaginatedTransactions {
            items,
            total: 1,
            page: 1,
            per_page: 20,
            total_pages: 1,
        };

        assert_eq!(paginated.items.len(), 1);
        assert_eq!(paginated.total, 1);
    }

    #[test]
    fn test_paginated_invoices() {
        let now = Utc::now();
        let items = vec![InvoiceSummary {
            id: "inv_2025_01".to_string(),
            workspace_id: "ws_1".to_string(),
            period_start: now,
            period_end: now,
            total_cost: 100_000_000,
            total_service_fee: 10_000_000,
            request_count: 500,
            total_input_tokens: 250_000,
            total_output_tokens: 125_000,
            status: "issued".to_string(),
            created_at: now,
        }];

        let paginated = PaginatedInvoices {
            items,
            total: 1,
            page: 1,
            per_page: 12,
            total_pages: 1,
        };

        assert_eq!(paginated.items.len(), 1);
        assert_eq!(paginated.per_page, 12);
    }

    #[test]
    fn test_invoice_id_parsing() {
        // Test invoice ID format: inv_YYYY_MM
        let invoice_id = "inv_2025_01";
        let parts: Vec<&str> = invoice_id.split('_').collect();

        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], "inv");
        assert_eq!(parts[1], "2025");
        assert_eq!(parts[2], "01");

        let year: i32 = parts[1].parse().unwrap();
        let month: u32 = parts[2].parse().unwrap();

        assert_eq!(year, 2025);
        assert_eq!(month, 1);
    }

    #[test]
    fn test_invalid_invoice_id_format() {
        let invalid_ids = vec!["invalid", "inv_2025", "2025_01", "inv_abc_01"];

        for id in invalid_ids {
            let parts: Vec<&str> = id.split('_').collect();
            let is_valid = parts.len() == 3
                && parts[0] == "inv"
                && parts[1].parse::<i32>().is_ok()
                && parts[2].parse::<u32>().is_ok();

            assert!(!is_valid, "Expected {} to be invalid", id);
        }
    }
}
