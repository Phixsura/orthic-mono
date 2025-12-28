//! Endpoint DTOs for request/response.

use chrono::{DateTime, Utc};
use orthic_storage::Endpoint;
use serde::{Deserialize, Serialize};

use crate::service::{
    CreateEndpointParams, ListEndpointsQuery, PaginatedEndpoints, UpdateEndpointParams,
};

/// Request to create a new endpoint.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEndpointRequest {
    /// Display name.
    pub name: String,
    /// Model identifier (e.g., "gpt-4", "claude-3-opus").
    pub model: String,
    /// Provider ID.
    pub provider_id: String,
    /// Requests per minute limit.
    #[serde(default)]
    pub rpm_limit: Option<i32>,
    /// Tokens per minute limit.
    #[serde(default)]
    pub tpm_limit: Option<i32>,
    /// Requests per day limit.
    #[serde(default)]
    pub rpd_limit: Option<i32>,
    /// Tokens per day limit.
    #[serde(default)]
    pub tpd_limit: Option<i64>,
    /// Monthly token limit.
    #[serde(default)]
    pub tpm_limit_monthly: Option<i64>,
    /// Monthly request limit.
    #[serde(default)]
    pub rpm_limit_monthly: Option<i32>,
    /// Fallback endpoint ID.
    #[serde(default)]
    pub fallback_endpoint_id: Option<String>,
    /// PII action ("mask", "block", "allow").
    #[serde(default)]
    pub pii_action: Option<String>,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

impl CreateEndpointRequest {
    /// Convert to service params with owner info.
    pub fn into_params(
        self,
        owner_id: String,
        owner_type: String,
        organization_id: Option<String>,
    ) -> CreateEndpointParams {
        CreateEndpointParams {
            name: self.name,
            model: self.model,
            provider_id: self.provider_id,
            owner_id,
            owner_type,
            organization_id,
            rpm_limit: self.rpm_limit,
            tpm_limit: self.tpm_limit,
            rpd_limit: self.rpd_limit,
            tpd_limit: self.tpd_limit,
            tpm_limit_monthly: self.tpm_limit_monthly,
            rpm_limit_monthly: self.rpm_limit_monthly,
            fallback_endpoint_id: self.fallback_endpoint_id,
            pii_action: self.pii_action,
            metadata: self.metadata,
        }
    }
}

/// Request to update an endpoint.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEndpointRequest {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New RPM limit.
    #[serde(default)]
    pub rpm_limit: Option<i32>,
    /// New TPM limit.
    #[serde(default)]
    pub tpm_limit: Option<i32>,
    /// New PII action.
    #[serde(default)]
    pub pii_action: Option<String>,
    /// Enable or disable the endpoint.
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl From<UpdateEndpointRequest> for UpdateEndpointParams {
    fn from(req: UpdateEndpointRequest) -> Self {
        UpdateEndpointParams {
            name: req.name,
            rpm_limit: req.rpm_limit,
            tpm_limit: req.tpm_limit,
            pii_action: req.pii_action,
            enabled: req.enabled,
        }
    }
}

/// Query parameters for listing endpoints.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListEndpointsParams {
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Filter by provider ID.
    pub provider_id: Option<String>,
    /// Filter by model name (partial match).
    pub model: Option<String>,
    /// Page number (1-based).
    pub page: Option<u32>,
    /// Items per page.
    pub per_page: Option<u32>,
}

impl From<ListEndpointsParams> for ListEndpointsQuery {
    fn from(params: ListEndpointsParams) -> Self {
        ListEndpointsQuery {
            enabled: params.enabled,
            provider_id: params.provider_id,
            model_contains: params.model,
            page: params.page,
            per_page: params.per_page,
        }
    }
}

/// Endpoint response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointResponse {
    pub id: String,
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub rpm_limit_monthly: Option<i32>,
    pub fallback_endpoint_id: Option<String>,
    pub pii_action: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Endpoint> for EndpointResponse {
    fn from(ep: Endpoint) -> Self {
        EndpointResponse {
            id: ep.id,
            name: ep.name,
            model: ep.model,
            provider_id: ep.provider_id,
            owner_id: ep.owner_id,
            owner_type: ep.owner_type,
            organization_id: ep.organization_id,
            rpm_limit: ep.rpm_limit,
            tpm_limit: ep.tpm_limit,
            rpd_limit: ep.rpd_limit,
            tpd_limit: ep.tpd_limit,
            tpm_limit_monthly: ep.tpm_limit_monthly,
            rpm_limit_monthly: ep.rpm_limit_monthly,
            fallback_endpoint_id: ep.fallback_endpoint_id,
            pii_action: ep.pii_action,
            enabled: ep.enabled,
            metadata: ep.metadata,
            created_at: ep.created_at,
            updated_at: ep.updated_at,
        }
    }
}

/// Paginated endpoints response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointListResponse {
    pub endpoints: Vec<EndpointResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

impl From<PaginatedEndpoints> for EndpointListResponse {
    fn from(paginated: PaginatedEndpoints) -> Self {
        EndpointListResponse {
            endpoints: paginated
                .items
                .into_iter()
                .map(EndpointResponse::from)
                .collect(),
            total: paginated.total,
            page: paginated.page,
            per_page: paginated.per_page,
            total_pages: paginated.total_pages,
        }
    }
}
