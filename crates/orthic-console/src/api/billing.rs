//! Billing management API handlers.
//!
//! REST API endpoints for billing operations:
//! - GET /api/credits - Get credit account info
//! - POST /api/credits/topup - Add credits
//! - GET /api/credits/transactions - Transaction history
//! - GET /api/billing/invoices - Invoice list
//! - GET /api/billing/invoices/:id - Invoice details

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Extension, Json, Router,
};
use std::sync::Arc;

use crate::dto::{
    CreditAccountResponse, InvoiceListResponse, InvoiceQueryParams, InvoiceResponse, TopupRequest,
    TopupResponse, TransactionListResponse, TransactionQueryParams,
};
use crate::error::ConsoleResult;
use crate::middleware::UserContext;
use crate::service::{BillingService, InvoiceQuery, TopupParams, TransactionQuery};
use crate::state::AppState;

/// Create credit/billing routes.
pub fn billing_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Credit account endpoints
        .route("/api/credits", get(get_credits))
        .route("/api/credits/topup", post(topup_credits))
        .route("/api/credits/transactions", get(get_transactions))
        // Invoice endpoints
        .route("/api/billing/invoices", get(list_invoices))
        .route("/api/billing/invoices/{id}", get(get_invoice))
}

/// GET /api/credits
///
/// Get credit account information.
async fn get_credits(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
) -> ConsoleResult<Json<CreditAccountResponse>> {
    let service = BillingService::new(state.store.clone());
    let account = service.get_account(&user.user_id).await?;
    Ok(Json(CreditAccountResponse::from(account)))
}

/// POST /api/credits/topup
///
/// Add credits to the account.
async fn topup_credits(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<TopupRequest>,
) -> ConsoleResult<Json<TopupResponse>> {
    let service = BillingService::new(state.store.clone());

    let params = TopupParams {
        amount: req.amount,
        reference_id: req.reference_id,
        description: req.description,
    };

    let txn = service.topup(&user.user_id, params).await?;
    Ok(Json(TopupResponse::from(txn)))
}

/// GET /api/credits/transactions
///
/// Get transaction history.
async fn get_transactions(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<TransactionQueryParams>,
) -> ConsoleResult<Json<TransactionListResponse>> {
    let service = BillingService::new(state.store.clone());

    let query = TransactionQuery {
        txn_type: params.txn_type,
        start_date: params.start_date,
        end_date: params.end_date,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.get_transactions(&user.user_id, query).await?;
    Ok(Json(TransactionListResponse::from(result)))
}

/// GET /api/billing/invoices
///
/// Get invoice list.
async fn list_invoices(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<InvoiceQueryParams>,
) -> ConsoleResult<Json<InvoiceListResponse>> {
    let service = BillingService::new(state.store.clone());

    let query = InvoiceQuery {
        status: params.status,
        year: params.year,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.get_invoices(&user.user_id, query).await?;
    Ok(Json(InvoiceListResponse::from(result)))
}

/// GET /api/billing/invoices/:id
///
/// Get a specific invoice by ID.
async fn get_invoice(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(invoice_id): Path<String>,
) -> ConsoleResult<Json<InvoiceResponse>> {
    let service = BillingService::new(state.store.clone());
    let invoice = service.get_invoice(&user.user_id, &invoice_id).await?;
    Ok(Json(InvoiceResponse::from(invoice)))
}
