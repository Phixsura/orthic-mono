//! Billing management DTOs.
//!
//! Request and response types for billing API endpoints:
//! - Credit account management
//! - Transaction history
//! - Invoice management

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::service::{
    CreditAccountInfo, InvoiceSummary, PaginatedInvoices, PaginatedTransactions, TransactionInfo,
};

// ============================================================================
// Credit Account DTOs
// ============================================================================

/// Credit account response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditAccountResponse {
    /// Account ID.
    pub id: String,
    /// Owner ID.
    pub owner_id: String,
    /// Current balance in microcents.
    pub balance: i64,
    /// Balance formatted as currency string (e.g., "$10.0000").
    pub balance_formatted: String,
    /// Currency code (e.g., "USD").
    pub currency: String,
    /// Credit limit in microcents.
    pub credit_limit: Option<i64>,
    /// Credit limit formatted as currency string.
    pub credit_limit_formatted: Option<String>,
    /// Account status ("active", "suspended", etc.).
    pub status: String,
    /// Available balance (balance + credit_limit) in microcents.
    pub available: i64,
    /// Available balance formatted as currency string.
    pub available_formatted: String,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
    /// Last updated timestamp.
    pub updated_at: DateTime<Utc>,
}

impl From<CreditAccountInfo> for CreditAccountResponse {
    fn from(a: CreditAccountInfo) -> Self {
        Self {
            id: a.id,
            owner_id: a.owner_id,
            balance: a.balance,
            balance_formatted: format_microcents(a.balance),
            currency: a.currency,
            credit_limit: a.credit_limit,
            credit_limit_formatted: a.credit_limit.map(format_microcents),
            status: a.status,
            available: a.available,
            available_formatted: format_microcents(a.available),
            created_at: a.created_at,
            updated_at: a.updated_at,
        }
    }
}

// ============================================================================
// Transaction DTOs
// ============================================================================

/// Transaction response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionResponse {
    /// Transaction ID.
    pub id: i64,
    /// Account ID.
    pub account_id: String,
    /// Transaction type (topup, usage, refund, adjustment).
    pub txn_type: String,
    /// Amount in microcents (positive for credit, negative for debit).
    pub amount: i64,
    /// Amount formatted as currency string.
    pub amount_formatted: String,
    /// Balance after this transaction in microcents.
    pub balance_after: i64,
    /// Balance after formatted as currency string.
    pub balance_after_formatted: String,
    /// Reference ID (e.g., payment ID, usage record ID).
    pub reference_id: Option<String>,
    /// Description.
    pub description: Option<String>,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

impl From<TransactionInfo> for TransactionResponse {
    fn from(t: TransactionInfo) -> Self {
        Self {
            id: t.id,
            account_id: t.account_id,
            txn_type: t.txn_type,
            amount: t.amount,
            amount_formatted: format_microcents(t.amount),
            balance_after: t.balance_after,
            balance_after_formatted: format_microcents(t.balance_after),
            reference_id: t.reference_id,
            description: t.description,
            created_at: t.created_at,
        }
    }
}

/// Paginated transaction list response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionListResponse {
    /// List of transactions.
    pub items: Vec<TransactionResponse>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

impl From<PaginatedTransactions> for TransactionListResponse {
    fn from(p: PaginatedTransactions) -> Self {
        Self {
            items: p.items.into_iter().map(TransactionResponse::from).collect(),
            total: p.total,
            page: p.page,
            per_page: p.per_page,
            total_pages: p.total_pages,
        }
    }
}

/// Query parameters for transactions.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionQueryParams {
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

// ============================================================================
// Topup DTOs
// ============================================================================

/// Topup request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopupRequest {
    /// Amount in microcents (must be positive).
    pub amount: i64,
    /// Payment reference ID (e.g., Stripe payment ID).
    pub reference_id: Option<String>,
    /// Description.
    pub description: Option<String>,
}

/// Topup response (returns the transaction).
pub type TopupResponse = TransactionResponse;

// ============================================================================
// Invoice DTOs
// ============================================================================

/// Invoice summary response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceResponse {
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
    /// Total cost formatted as currency string.
    pub total_cost_formatted: String,
    /// Total service fees in microcents.
    pub total_service_fee: i64,
    /// Total service fee formatted as currency string.
    pub total_service_fee_formatted: String,
    /// Total request count.
    pub request_count: i64,
    /// Total input tokens.
    pub total_input_tokens: i64,
    /// Total output tokens.
    pub total_output_tokens: i64,
    /// Total tokens.
    pub total_tokens: i64,
    /// Invoice status ("draft", "issued", "paid").
    pub status: String,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

impl From<InvoiceSummary> for InvoiceResponse {
    fn from(i: InvoiceSummary) -> Self {
        Self {
            id: i.id,
            owner_id: i.owner_id,
            period_start: i.period_start,
            period_end: i.period_end,
            total_cost: i.total_cost,
            total_cost_formatted: format_microcents(i.total_cost),
            total_service_fee: i.total_service_fee,
            total_service_fee_formatted: format_microcents(i.total_service_fee),
            request_count: i.request_count,
            total_input_tokens: i.total_input_tokens,
            total_output_tokens: i.total_output_tokens,
            total_tokens: i.total_input_tokens + i.total_output_tokens,
            status: i.status,
            created_at: i.created_at,
        }
    }
}

/// Paginated invoice list response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceListResponse {
    /// List of invoices.
    pub items: Vec<InvoiceResponse>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

impl From<PaginatedInvoices> for InvoiceListResponse {
    fn from(p: PaginatedInvoices) -> Self {
        Self {
            items: p.items.into_iter().map(InvoiceResponse::from).collect(),
            total: p.total,
            page: p.page,
            per_page: p.per_page,
            total_pages: p.total_pages,
        }
    }
}

/// Query parameters for invoices.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceQueryParams {
    /// Filter by status.
    pub status: Option<String>,
    /// Filter by year.
    pub year: Option<i32>,
    /// Pagination: page number (1-based).
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Format microcents as a currency string.
///
/// Microcents = 1/1,000,000 of a cent = 1/100,000,000 of a dollar.
/// Example: 100_000_000 microcents = $1.0000
fn format_microcents(microcents: i64) -> String {
    let dollars = microcents as f64 / 100_000_000.0;
    if microcents < 0 {
        format!("-${:.4}", dollars.abs())
    } else {
        format!("${:.4}", dollars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_microcents() {
        assert_eq!(format_microcents(100_000_000), "$1.0000");
        assert_eq!(format_microcents(50_000_000), "$0.5000");
        assert_eq!(format_microcents(1_000_000), "$0.0100");
        assert_eq!(format_microcents(0), "$0.0000");
        assert_eq!(format_microcents(-100_000_000), "-$1.0000");
    }

    #[test]
    fn test_transaction_query_params_deserialize() {
        let json = r#"{"txnType": "topup", "page": 1, "perPage": 20}"#;
        let params: TransactionQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.txn_type, Some("topup".to_string()));
        assert_eq!(params.page, Some(1));
        assert_eq!(params.per_page, Some(20));
    }

    #[test]
    fn test_invoice_query_params_deserialize() {
        let json = r#"{"status": "issued", "year": 2025}"#;
        let params: InvoiceQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.status, Some("issued".to_string()));
        assert_eq!(params.year, Some(2025));
    }
}
