//! Billing management API handlers.
//!
//! REST API endpoints for billing operations:
//! - GET /credits - Get credit account info
//! - POST /credits/topup - Add credits
//! - GET /credits/transactions - Transaction history
//! - GET /billing/invoices - Invoice list
//! - GET /billing/invoices/:id - Invoice details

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
use crate::middleware::{StrictWorkspaceId, UserContext};
use crate::service::{InvoiceQuery, TopupParams, TransactionQuery};
use crate::state::AppState;

/// Create credit/billing routes.
pub fn billing_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Credit account endpoints
        .route("/credits", get(get_credits))
        .route("/credits/topup", post(topup_credits))
        .route("/credits/transactions", get(get_transactions))
        // Invoice endpoints
        .route("/billing/invoices", get(list_invoices))
        .route("/billing/invoices/{id}", get(get_invoice))
}

/// GET /credits
///
/// Get credit account information.
async fn get_credits(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
) -> ConsoleResult<Json<CreditAccountResponse>> {
    let service = state.billing_service.clone();
    let account = service.get_account(&workspace_id).await?;
    Ok(Json(CreditAccountResponse::from(account)))
}

/// POST /credits/topup
///
/// Add credits to the account.
async fn topup_credits(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Json(req): Json<TopupRequest>,
) -> ConsoleResult<Json<TopupResponse>> {
    let service = state.billing_service.clone();

    let params = TopupParams {
        amount: req.amount,
        reference_id: req.reference_id,
        description: req.description,
    };

    let txn = service.topup(&workspace_id, params).await?;
    Ok(Json(TopupResponse::from(txn)))
}

/// GET /credits/transactions
///
/// Get transaction history.
async fn get_transactions(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<TransactionQueryParams>,
) -> ConsoleResult<Json<TransactionListResponse>> {
    let service = state.billing_service.clone();

    let query = TransactionQuery {
        txn_type: params.txn_type,
        start_date: params.start_date,
        end_date: params.end_date,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.get_transactions(&workspace_id, query).await?;
    Ok(Json(TransactionListResponse::from(result)))
}

/// GET /billing/invoices
///
/// Get invoice list.
async fn list_invoices(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<InvoiceQueryParams>,
) -> ConsoleResult<Json<InvoiceListResponse>> {
    let service = state.billing_service.clone();

    let query = InvoiceQuery {
        status: params.status,
        year: params.year,
        page: params.page,
        per_page: params.per_page,
    };

    let result = service.get_invoices(&workspace_id, query).await?;
    Ok(Json(InvoiceListResponse::from(result)))
}

/// GET /billing/invoices/:id
///
/// Get a specific invoice by ID.
async fn get_invoice(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(invoice_id): Path<String>,
) -> ConsoleResult<Json<InvoiceResponse>> {
    let service = state.billing_service.clone();
    let invoice = service.get_invoice(&workspace_id, &invoice_id).await?;
    Ok(Json(InvoiceResponse::from(invoice)))
}
