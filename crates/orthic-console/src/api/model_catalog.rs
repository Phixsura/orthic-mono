//! Model Catalog API handlers.
//!
//! Read-only endpoints for browsing the model catalog:
//! - GET /model-catalog           - List models with filtering/pagination/search
//! - GET /model-catalog/filters   - Get distinct provider_types and modes
//! - GET /model-catalog/exchange-rates - Daily-cached exchange rates

use axum::{
    extract::{Query, State},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::dto::model_catalog::{
    CatalogFiltersResponse, ListModelCatalogParams, ModelCatalogListResponse, ModelCatalogResponse,
};
use crate::dto::normalize_pagination;
use crate::error::ConsoleResult;
use crate::state::AppState;

/// Daily-cached exchange rates.
#[derive(Clone, Serialize)]
pub struct ExchangeRateCache {
    pub rates: ExchangeRateResponse,
    pub date: String, // "2026-03-18"
}

/// Response for GET /exchange-rates.
#[derive(Clone, Serialize)]
pub struct ExchangeRateResponse {
    pub usd_cny: f64,
    pub updated_at: String,
    pub source: String,
}

/// Open Exchange Rates API response (free tier).
#[derive(Deserialize)]
struct ErApiResponse {
    rates: std::collections::HashMap<String, f64>,
}

/// In-memory daily cache (cheap, one entry).
static RATE_CACHE: std::sync::OnceLock<RwLock<Option<ExchangeRateCache>>> =
    std::sync::OnceLock::new();

fn rate_cache() -> &'static RwLock<Option<ExchangeRateCache>> {
    RATE_CACHE.get_or_init(|| RwLock::new(None))
}

/// Fetch USD→CNY rate from free API, cache for the day.
async fn fetch_usd_cny(client: &reqwest::Client) -> ExchangeRateResponse {
    let today = Utc::now().format("%Y-%m-%d").to_string();

    // Check cache
    {
        let cache = rate_cache().read().await;
        if let Some(ref c) = *cache {
            if c.date == today {
                return c.rates.clone();
            }
        }
    }

    // Fetch from open.er-api.com (free, no key required)
    let rate = match client
        .get("https://open.er-api.com/v6/latest/USD")
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
    {
        Ok(resp) => match resp.json::<ErApiResponse>().await {
            Ok(data) => data.rates.get("CNY").copied().unwrap_or(7.23),
            Err(_) => 7.23,
        },
        Err(_) => 7.23,
    };

    let response = ExchangeRateResponse {
        usd_cny: rate,
        updated_at: today.clone(),
        source: "open.er-api.com".to_string(),
    };

    // Update cache
    {
        let mut cache = rate_cache().write().await;
        *cache = Some(ExchangeRateCache {
            rates: response.clone(),
            date: today,
        });
    }

    response
}

/// Create model catalog routes.
pub fn model_catalog_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/model-catalog", get(list_model_catalog))
        .route("/model-catalog/filters", get(get_catalog_filters))
        .route("/model-catalog/exchange-rates", get(get_exchange_rates))
}

/// GET /api/admin/model-catalog - List model catalog entries.
async fn list_model_catalog(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListModelCatalogParams>,
) -> ConsoleResult<impl IntoResponse> {
    let (page, per_page) = normalize_pagination(params.page, params.per_page);
    let offset = (page - 1) * per_page;

    // Build dynamic WHERE clause
    let mut conditions = Vec::new();
    let mut bind_idx = 1u32;

    if params.provider_type.is_some() {
        conditions.push(format!("provider_type = ${bind_idx}"));
        bind_idx += 1;
    }
    if params.mode.is_some() {
        conditions.push(format!("mode = ${bind_idx}"));
        bind_idx += 1;
    }
    if params.search.is_some() {
        conditions.push(format!("model_id ILIKE ${bind_idx}"));
        bind_idx += 1;
    }
    if params.supports_vision == Some(true) {
        conditions.push("supports_vision = true".to_string());
    }
    if params.supports_function_calling == Some(true) {
        conditions.push("supports_function_calling = true".to_string());
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };

    // Count query
    let count_sql = format!("SELECT COUNT(*) as count FROM model_catalog {where_clause}");
    let mut count_query = sqlx::query_scalar::<_, i64>(&count_sql);

    // Bind params for count
    if let Some(ref pt) = params.provider_type {
        count_query = count_query.bind(pt);
    }
    if let Some(ref m) = params.mode {
        count_query = count_query.bind(m);
    }
    if let Some(ref s) = params.search {
        count_query = count_query.bind(format!("%{s}%"));
    }

    let total = count_query.fetch_one(&state.pool).await.unwrap_or(0);

    // Data query
    let data_sql = format!(
        "SELECT provider_type, model_id, mode, \
         input_cost_per_million_tokens, output_cost_per_million_tokens, \
         max_input_tokens, max_output_tokens, \
         supports_vision, supports_function_calling, supports_streaming, source \
         FROM model_catalog {where_clause} \
         ORDER BY provider_type, model_id \
         LIMIT ${bind_idx} OFFSET ${}",
        bind_idx + 1
    );

    #[derive(sqlx::FromRow)]
    struct Row {
        provider_type: String,
        model_id: String,
        mode: String,
        input_cost_per_million_tokens: rust_decimal::Decimal,
        output_cost_per_million_tokens: rust_decimal::Decimal,
        max_input_tokens: i32,
        max_output_tokens: i32,
        supports_vision: bool,
        supports_function_calling: bool,
        supports_streaming: bool,
        source: String,
    }

    let mut data_query = sqlx::query_as::<_, Row>(&data_sql);

    if let Some(ref pt) = params.provider_type {
        data_query = data_query.bind(pt);
    }
    if let Some(ref m) = params.mode {
        data_query = data_query.bind(m);
    }
    if let Some(ref s) = params.search {
        data_query = data_query.bind(format!("%{s}%"));
    }
    data_query = data_query.bind(per_page).bind(offset);

    let rows = data_query.fetch_all(&state.pool).await.unwrap_or_default();

    use rust_decimal::prelude::ToPrimitive;
    let models: Vec<ModelCatalogResponse> = rows
        .into_iter()
        .map(|r| ModelCatalogResponse {
            provider_type: r.provider_type,
            model_id: r.model_id,
            mode: r.mode,
            input_cost_per_million_tokens: r.input_cost_per_million_tokens.to_f64().unwrap_or(0.0),
            output_cost_per_million_tokens: r
                .output_cost_per_million_tokens
                .to_f64()
                .unwrap_or(0.0),
            max_input_tokens: r.max_input_tokens,
            max_output_tokens: r.max_output_tokens,
            supports_vision: r.supports_vision,
            supports_function_calling: r.supports_function_calling,
            supports_streaming: r.supports_streaming,
            source: r.source,
        })
        .collect();

    let total_pages = if per_page > 0 {
        (total + per_page - 1) / per_page
    } else {
        0
    };

    Ok(Json(ModelCatalogListResponse {
        models,
        total,
        page,
        per_page,
        total_pages,
    }))
}

/// GET /api/admin/model-catalog/filters - Get available filter options.
async fn get_catalog_filters(
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<impl IntoResponse> {
    let provider_types: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT provider_type FROM model_catalog ORDER BY provider_type",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let modes: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT mode FROM model_catalog ORDER BY mode")
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();

    let total_models: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM model_catalog")
            .fetch_one(&state.pool)
            .await
            .unwrap_or(0);

    Ok(Json(CatalogFiltersResponse {
        provider_types,
        modes,
        total_models,
    }))
}

/// GET /api/admin/model-catalog/exchange-rates - Daily-cached exchange rates.
async fn get_exchange_rates(
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<impl IntoResponse> {
    let rates = fetch_usd_cny(&state.http_client).await;
    Ok(Json(rates))
}
