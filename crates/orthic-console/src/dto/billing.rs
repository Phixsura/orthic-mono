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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreditAccountResponse {
    /// Account ID.
    pub id: String,
    /// Workspace ID.
    pub workspace_id: String,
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
            workspace_id: a.workspace_id,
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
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
#[serde(rename_all = "snake_case")]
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct InvoiceResponse {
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
            workspace_id: i.workspace_id,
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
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
#[serde(rename_all = "snake_case")]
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
    fn test_format_microcents_precision() {
        // Test small amounts with high precision
        assert_eq!(format_microcents(1), "$0.0000");
        assert_eq!(format_microcents(100), "$0.0000");
        assert_eq!(format_microcents(10_000), "$0.0001");
        assert_eq!(format_microcents(100_000), "$0.0010");

        // Test large amounts
        assert_eq!(format_microcents(1_000_000_000), "$10.0000");
        assert_eq!(format_microcents(10_000_000_000), "$100.0000");
    }

    #[test]
    fn test_format_microcents_negative() {
        assert_eq!(format_microcents(-1), "-$0.0000");
        assert_eq!(format_microcents(-50_000_000), "-$0.5000");
        assert_eq!(format_microcents(-1_000_000_000), "-$10.0000");
    }

    #[test]
    fn test_transaction_query_params_deserialize() {
        let json = r#"{"txn_type": "topup", "page": 1, "per_page": 20}"#;
        let params: TransactionQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.txn_type, Some("topup".to_string()));
        assert_eq!(params.page, Some(1));
        assert_eq!(params.per_page, Some(20));
    }

    #[test]
    fn test_transaction_query_params_with_dates() {
        let json = r#"{"txn_type": "usage", "start_date": "2025-01-01T00:00:00Z", "end_date": "2025-01-31T23:59:59Z"}"#;
        let params: TransactionQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.txn_type, Some("usage".to_string()));
        assert!(params.start_date.is_some());
        assert!(params.end_date.is_some());
    }

    #[test]
    fn test_invoice_query_params_deserialize() {
        let json = r#"{"status": "issued", "year": 2025}"#;
        let params: InvoiceQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.status, Some("issued".to_string()));
        assert_eq!(params.year, Some(2025));
    }

    #[test]
    fn test_invoice_query_params_empty() {
        let json = r#"{}"#;
        let params: InvoiceQueryParams = serde_json::from_str(json).unwrap();
        assert!(params.status.is_none());
        assert!(params.year.is_none());
        assert!(params.page.is_none());
        assert!(params.per_page.is_none());
    }

    #[test]
    fn test_topup_request_deserialize() {
        let json = r#"{"amount": 100000000, "reference_id": "stripe_123", "description": "Test"}"#;
        let request: TopupRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.amount, 100_000_000);
        assert_eq!(request.reference_id, Some("stripe_123".to_string()));
        assert_eq!(request.description, Some("Test".to_string()));
    }

    #[test]
    fn test_topup_request_minimal() {
        let json = r#"{"amount": 50000000}"#;
        let request: TopupRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.amount, 50_000_000);
        assert!(request.reference_id.is_none());
        assert!(request.description.is_none());
    }

    #[test]
    fn test_credit_account_response_from() {
        let now = Utc::now();
        let info = CreditAccountInfo {
            id: "acc_123".to_string(),
            workspace_id: "ws_456".to_string(),
            balance: 100_000_000,
            currency: "USD".to_string(),
            credit_limit: Some(50_000_000),
            status: "active".to_string(),
            available: 150_000_000,
            created_at: now,
            updated_at: now,
        };

        let response = CreditAccountResponse::from(info);

        assert_eq!(response.id, "acc_123");
        assert_eq!(response.workspace_id, "ws_456");
        assert_eq!(response.balance, 100_000_000);
        assert_eq!(response.balance_formatted, "$1.0000");
        assert_eq!(response.currency, "USD");
        assert_eq!(response.credit_limit, Some(50_000_000));
        assert_eq!(response.credit_limit_formatted, Some("$0.5000".to_string()));
        assert_eq!(response.available, 150_000_000);
        assert_eq!(response.available_formatted, "$1.5000");
        assert_eq!(response.status, "active");
    }

    #[test]
    fn test_credit_account_response_no_credit_limit() {
        let now = Utc::now();
        let info = CreditAccountInfo {
            id: "acc_123".to_string(),
            workspace_id: "ws_456".to_string(),
            balance: 100_000_000,
            currency: "USD".to_string(),
            credit_limit: None,
            status: "active".to_string(),
            available: 100_000_000,
            created_at: now,
            updated_at: now,
        };

        let response = CreditAccountResponse::from(info);

        assert!(response.credit_limit.is_none());
        assert!(response.credit_limit_formatted.is_none());
    }

    #[test]
    fn test_transaction_response_from() {
        let now = Utc::now();
        let info = TransactionInfo {
            id: 1001,
            account_id: "acc_123".to_string(),
            txn_type: "topup".to_string(),
            amount: 100_000_000,
            balance_after: 200_000_000,
            reference_id: Some("ref_abc".to_string()),
            description: Some("Test topup".to_string()),
            created_at: now,
        };

        let response = TransactionResponse::from(info);

        assert_eq!(response.id, 1001);
        assert_eq!(response.account_id, "acc_123");
        assert_eq!(response.txn_type, "topup");
        assert_eq!(response.amount, 100_000_000);
        assert_eq!(response.amount_formatted, "$1.0000");
        assert_eq!(response.balance_after, 200_000_000);
        assert_eq!(response.balance_after_formatted, "$2.0000");
    }

    #[test]
    fn test_transaction_response_negative_amount() {
        let now = Utc::now();
        let info = TransactionInfo {
            id: 1002,
            account_id: "acc_123".to_string(),
            txn_type: "usage".to_string(),
            amount: -50_000_000,
            balance_after: 150_000_000,
            reference_id: None,
            description: None,
            created_at: now,
        };

        let response = TransactionResponse::from(info);

        assert_eq!(response.amount, -50_000_000);
        assert_eq!(response.amount_formatted, "-$0.5000");
    }

    #[test]
    fn test_invoice_response_from() {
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

        let response = InvoiceResponse::from(summary);

        assert_eq!(response.id, "inv_2025_01");
        assert_eq!(response.workspace_id, "ws_456");
        assert_eq!(response.total_cost, 250_000_000);
        assert_eq!(response.total_cost_formatted, "$2.5000");
        assert_eq!(response.total_service_fee, 25_000_000);
        assert_eq!(response.total_service_fee_formatted, "$0.2500");
        assert_eq!(response.request_count, 1000);
        assert_eq!(response.total_input_tokens, 500_000);
        assert_eq!(response.total_output_tokens, 250_000);
        assert_eq!(response.total_tokens, 750_000);
        assert_eq!(response.status, "issued");
    }

    #[test]
    fn test_transaction_list_response_from() {
        let now = Utc::now();
        let paginated = PaginatedTransactions {
            items: vec![TransactionInfo {
                id: 1,
                account_id: "acc_1".to_string(),
                txn_type: "topup".to_string(),
                amount: 100_000_000,
                balance_after: 100_000_000,
                reference_id: None,
                description: None,
                created_at: now,
            }],
            total: 1,
            page: 1,
            per_page: 20,
            total_pages: 1,
        };

        let response = TransactionListResponse::from(paginated);

        assert_eq!(response.items.len(), 1);
        assert_eq!(response.total, 1);
        assert_eq!(response.page, 1);
        assert_eq!(response.per_page, 20);
        assert_eq!(response.total_pages, 1);
    }

    #[test]
    fn test_invoice_list_response_from() {
        let now = Utc::now();
        let paginated = PaginatedInvoices {
            items: vec![InvoiceSummary {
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
            }],
            total: 1,
            page: 1,
            per_page: 12,
            total_pages: 1,
        };

        let response = InvoiceListResponse::from(paginated);

        assert_eq!(response.items.len(), 1);
        assert_eq!(response.total, 1);
        assert_eq!(response.items[0].total_tokens, 375_000);
    }

    #[test]
    fn test_credit_account_response_serialize() {
        let now = Utc::now();
        let info = CreditAccountInfo {
            id: "acc_test".to_string(),
            workspace_id: "ws_test".to_string(),
            balance: 100_000_000,
            currency: "USD".to_string(),
            credit_limit: None,
            status: "active".to_string(),
            available: 100_000_000,
            created_at: now,
            updated_at: now,
        };

        let response = CreditAccountResponse::from(info);
        let json = serde_json::to_string(&response).unwrap();

        // Verify snake_case serialization
        assert!(json.contains("\"workspace_id\""));
        assert!(json.contains("\"balance_formatted\""));
        assert!(json.contains("\"credit_limit\""));
        assert!(json.contains("\"available_formatted\""));
        assert!(json.contains("\"created_at\""));
        assert!(json.contains("\"updated_at\""));
    }
}
