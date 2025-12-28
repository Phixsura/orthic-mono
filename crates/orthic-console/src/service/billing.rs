//! Billing management service.
//!
//! Provides business logic for billing operations:
//! - Credit account management (balance, status)
//! - Credit transactions (topup, history)
//! - Usage summaries for billing periods

use chrono::{DateTime, Datelike, Utc};
use orthic_storage::{BillingStore, Store};

use crate::error::{ConsoleError, ConsoleResult};

/// Credit account information.
#[derive(Debug, Clone)]
pub struct CreditAccountInfo {
    /// Account ID.
    pub id: String,
    /// Owner ID.
    pub owner_id: String,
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
#[derive(Debug, Clone)]
pub struct PaginatedTransactions {
    /// List of transactions.
    pub items: Vec<TransactionInfo>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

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
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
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
    pub owner_id: String,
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
#[derive(Debug, Clone)]
pub struct PaginatedInvoices {
    /// List of invoices.
    pub items: Vec<InvoiceSummary>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

/// Query parameters for invoices.
#[derive(Debug, Clone, Default)]
pub struct InvoiceQuery {
    /// Filter by status.
    pub status: Option<String>,
    /// Filter by year.
    pub year: Option<i32>,
    /// Pagination: page number (1-based).
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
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
    pub async fn get_account(&self, owner_id: &str) -> ConsoleResult<CreditAccountInfo> {
        let account = self
            .billing_store
            .get_or_create_account(owner_id)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        let available = account.balance + account.credit_limit.unwrap_or(0);

        Ok(CreditAccountInfo {
            id: account.id,
            owner_id: account.owner_id,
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
    pub async fn get_balance(&self, owner_id: &str) -> ConsoleResult<i64> {
        self.billing_store
            .get_balance(owner_id)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))
    }

    /// Check if account has sufficient balance.
    pub async fn check_balance(&self, owner_id: &str, amount: i64) -> ConsoleResult<bool> {
        self.billing_store
            .check_balance(owner_id, amount)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))
    }

    /// Add credits to account.
    pub async fn topup(
        &self,
        owner_id: &str,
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
                owner_id,
                params.amount,
                params.reference_id.as_deref(),
                params.description.as_deref(),
            )
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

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
        owner_id: &str,
        query: TransactionQuery,
    ) -> ConsoleResult<PaginatedTransactions> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);

        // Get all transactions (we'll filter and paginate in memory for now)
        // In production, this should use SQL pagination
        let limit = 1000; // Max transactions to fetch
        let all_txns = self
            .billing_store
            .get_transactions(owner_id, limit, 0)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        // Apply filters
        let filtered: Vec<TransactionInfo> = all_txns
            .into_iter()
            .filter(|t| {
                if let Some(ref txn_type) = query.txn_type {
                    if &t.txn_type != txn_type {
                        return false;
                    }
                }
                if let Some(start) = query.start_date {
                    if t.created_at < start {
                        return false;
                    }
                }
                if let Some(end) = query.end_date {
                    if t.created_at > end {
                        return false;
                    }
                }
                true
            })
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

        let total = filtered.len();
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<TransactionInfo> = filtered
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedTransactions {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get invoices (monthly billing statements).
    ///
    /// Note: This implementation generates invoices on-the-fly from usage data.
    /// In production, invoices should be pre-generated and stored.
    pub async fn get_invoices(
        &self,
        owner_id: &str,
        query: InvoiceQuery,
    ) -> ConsoleResult<PaginatedInvoices> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(12).min(24);

        // Generate invoices for the past 12 months
        let now = Utc::now();
        let target_year = query.year.unwrap_or(now.year());

        let mut invoices = Vec::new();

        // Generate monthly invoices for the target year
        for month in 1..=12 {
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
                // Skip future months
                if start > now {
                    continue;
                }

                // Get usage summary for this period
                let summary = self
                    .billing_store
                    .get_usage_summary(owner_id, start, end)
                    .await
                    .map_err(|e| ConsoleError::database_error(e.to_string()))?;

                // Determine status based on time
                let status = if end <= now {
                    "issued".to_string()
                } else {
                    "draft".to_string()
                };

                // Apply status filter
                if let Some(ref filter_status) = query.status {
                    if &status != filter_status {
                        continue;
                    }
                }

                let invoice_id = format!("inv_{}_{:02}", target_year, month);

                invoices.push(InvoiceSummary {
                    id: invoice_id,
                    owner_id: owner_id.to_string(),
                    period_start: start,
                    period_end: end,
                    total_cost: summary.total_cost,
                    total_service_fee: summary.total_service_fee,
                    request_count: summary.request_count,
                    total_input_tokens: summary.total_input_tokens,
                    total_output_tokens: summary.total_output_tokens,
                    status,
                    created_at: end,
                });
            }
        }

        // Sort by period_start descending (newest first)
        invoices.sort_by(|a, b| b.period_start.cmp(&a.period_start));

        let total = invoices.len();
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        let start = ((page - 1) * per_page) as usize;
        let items: Vec<InvoiceSummary> = invoices
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedInvoices {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get a specific invoice by ID.
    pub async fn get_invoice(
        &self,
        owner_id: &str,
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
            .get_usage_summary(owner_id, period_start, period_end)
            .await
            .map_err(|e| ConsoleError::database_error(e.to_string()))?;

        let now = Utc::now();
        let status = if period_end <= now {
            "issued".to_string()
        } else {
            "draft".to_string()
        };

        Ok(InvoiceSummary {
            id: invoice_id.to_string(),
            owner_id: owner_id.to_string(),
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
}
