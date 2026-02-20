//! Feedback DTOs for API layer.
//!
//! Data transfer objects for user feedback on LLM responses (Helicone-style).

use crate::service::{FeedbackInfo, FeedbackStatsInfo, FeedbackSummary, PaginatedFeedback};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Query parameters for listing feedback.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListFeedbackParams {
    pub rating: Option<i16>,
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

/// Query parameters for feedback stats.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FeedbackStatsParams {
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub group_by: Option<String>, // model, route, day, hour
}

/// Request to submit feedback.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct SubmitFeedbackRequest {
    /// The logid of the request to provide feedback for.
    pub request_id: String,
    /// Feedback rating: 1 = positive (thumbs up), -1 = negative (thumbs down).
    pub rating: i16,
    /// Optional comment from the user.
    pub comment: Option<String>,
    /// Optional tags like "accurate", "helpful", "incorrect".
    pub tags: Option<Vec<String>>,
}

/// Feedback response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct FeedbackResponse {
    pub id: i64,
    pub request_id: String,
    pub rating: i16,
    pub rating_label: String,
    pub comment: Option<String>,
    pub tags: Option<Vec<String>>,
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Feedback list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct FeedbackListResponse {
    pub items: Vec<FeedbackResponse>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}

/// Feedback stats item response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct FeedbackStatsItemResponse {
    pub group_value: Option<String>,
    pub total_count: i64,
    pub positive_count: i64,
    pub negative_count: i64,
    pub satisfaction_rate: f64,
}

/// Feedback summary response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct FeedbackSummaryResponse {
    pub total_count: i64,
    pub positive_count: i64,
    pub negative_count: i64,
    pub satisfaction_rate: f64,
    pub breakdown: Vec<FeedbackStatsItemResponse>,
}

impl From<FeedbackInfo> for FeedbackResponse {
    fn from(info: FeedbackInfo) -> Self {
        Self {
            id: info.id,
            request_id: info.logid,
            rating: info.rating,
            rating_label: info.rating_label,
            comment: info.comment,
            tags: info.tags,
            model: info.model,
            route_id: info.route_id,
            provider_id: info.provider_id,
            created_at: info.created_at,
        }
    }
}

impl From<PaginatedFeedback> for FeedbackListResponse {
    fn from(paginated: PaginatedFeedback) -> Self {
        Self {
            items: paginated.items.into_iter().map(Into::into).collect(),
            total: paginated.total,
            page: paginated.page,
            per_page: paginated.per_page,
            total_pages: paginated.total_pages,
        }
    }
}

impl From<FeedbackStatsInfo> for FeedbackStatsItemResponse {
    fn from(stats: FeedbackStatsInfo) -> Self {
        Self {
            group_value: stats.group_value,
            total_count: stats.total_count,
            positive_count: stats.positive_count,
            negative_count: stats.negative_count,
            satisfaction_rate: stats.satisfaction_rate,
        }
    }
}

impl From<FeedbackSummary> for FeedbackSummaryResponse {
    fn from(summary: FeedbackSummary) -> Self {
        Self {
            total_count: summary.total_count,
            positive_count: summary.positive_count,
            negative_count: summary.negative_count,
            satisfaction_rate: summary.satisfaction_rate,
            breakdown: summary.breakdown.into_iter().map(Into::into).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_submit_feedback_request_deserialize() {
        let json = r#"{
            "request_id": "log_12345678901234567890123456789012",
            "rating": 1,
            "comment": "Great response!"
        }"#;
        let req: SubmitFeedbackRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.request_id, "log_12345678901234567890123456789012");
        assert_eq!(req.rating, 1);
        assert_eq!(req.comment, Some("Great response!".to_string()));
    }

    #[test]
    fn test_submit_feedback_request_with_tags() {
        let json = r#"{
            "request_id": "log_test",
            "rating": -1,
            "tags": ["incorrect", "unhelpful"]
        }"#;
        let req: SubmitFeedbackRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.rating, -1);
        assert_eq!(
            req.tags,
            Some(vec!["incorrect".to_string(), "unhelpful".to_string()])
        );
    }

    #[test]
    fn test_list_feedback_params_defaults() {
        let params = ListFeedbackParams::default();
        assert!(params.rating.is_none());
        assert!(params.page.is_none());
    }
}
