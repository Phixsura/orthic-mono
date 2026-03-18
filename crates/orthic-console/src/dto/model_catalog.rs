//! Model Catalog DTOs.

use serde::{Deserialize, Serialize};

/// Query params for listing model catalog entries.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListModelCatalogParams {
    pub provider_type: Option<String>,
    pub mode: Option<String>,
    pub search: Option<String>,
    pub supports_vision: Option<bool>,
    pub supports_function_calling: Option<bool>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

/// Single model catalog entry response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ModelCatalogResponse {
    pub provider_type: String,
    pub model_id: String,
    pub mode: String,
    pub input_cost_per_million_tokens: f64,
    pub output_cost_per_million_tokens: f64,
    pub max_input_tokens: i32,
    pub max_output_tokens: i32,
    pub supports_vision: bool,
    pub supports_function_calling: bool,
    pub supports_streaming: bool,
    pub source: String,
}

/// Paginated model catalog list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ModelCatalogListResponse {
    pub models: Vec<ModelCatalogResponse>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}

/// Available filter options for the model catalog.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CatalogFiltersResponse {
    pub provider_types: Vec<String>,
    pub modes: Vec<String>,
    pub total_models: i64,
}
