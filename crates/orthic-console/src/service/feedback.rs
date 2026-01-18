//! Feedback service for orthic-console.
//!
//! Provides business logic for managing user feedback on LLM responses (Helicone-style).

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use orthic_storage::{
    ActorType, ChatLogStore, FeedbackQuery, FeedbackStatsGroupBy, FeedbackStore,
    RequestFeedbackChangeset, Store,
};
use serde::{Deserialize, Serialize};

/// Feedback service.
pub struct FeedbackService {
    feedback_store: FeedbackStore,
    chat_log_store: ChatLogStore,
}

/// Parameters for submitting feedback.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SubmitFeedbackParams {
    pub logid: String,
    pub rating: i16, // 1 = positive, -1 = negative
    pub comment: Option<String>,
    pub tags: Option<Vec<String>>,
    pub feedback_source: Option<String>,
    pub user_id: Option<String>,
}

/// Query parameters for listing feedback.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListFeedbackQuery {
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
pub struct FeedbackStatsQuery {
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub group_by: Option<String>, // model, route, day, hour
}

/// Feedback info for API responses.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct FeedbackInfo {
    pub id: i64,
    pub logid: String,
    pub rating: i16,
    pub rating_label: String, // "positive" or "negative"
    pub comment: Option<String>,
    pub tags: Option<Vec<String>>,
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub feedback_source: Option<String>,
    pub user_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Paginated feedback list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PaginatedFeedback {
    pub items: Vec<FeedbackInfo>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}

/// Feedback stats info.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct FeedbackStatsInfo {
    pub group_value: Option<String>,
    pub total_count: i64,
    pub positive_count: i64,
    pub negative_count: i64,
    pub satisfaction_rate: f64,
}

/// Feedback summary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct FeedbackSummary {
    pub total_count: i64,
    pub positive_count: i64,
    pub negative_count: i64,
    pub satisfaction_rate: f64,
    pub breakdown: Vec<FeedbackStatsInfo>,
}

impl FeedbackService {
    /// Create a new feedback service.
    pub fn new(store: Store) -> Self {
        Self {
            feedback_store: FeedbackStore::new(store.pool().clone()),
            chat_log_store: ChatLogStore::new(store.pool().clone()),
        }
    }

    /// Submit feedback for a request.
    ///
    /// Validates that the request exists and belongs to the workspace,
    /// then stores the feedback.
    pub async fn submit_feedback(
        &self,
        workspace_id: &str,
        organization_id: Option<&str>,
        params: SubmitFeedbackParams,
    ) -> ConsoleResult<FeedbackInfo> {
        // Validate rating
        if params.rating != 1 && params.rating != -1 {
            return Err(ConsoleError::validation_error(
                "Rating must be 1 (positive) or -1 (negative)",
            ));
        }

        // Verify the request exists and belongs to this workspace
        let chat_log = self
            .chat_log_store
            .get_by_logid_for_workspace(&params.logid, workspace_id)
            .await
            .map_err(|e| {
                if e.to_string().contains("not found") {
                    ConsoleError::not_found("request")
                } else {
                    ConsoleError::internal(e.to_string())
                }
            })?;

        // Build changeset with audit info
        let actor_id = params
            .user_id
            .clone()
            .unwrap_or_else(|| "system".to_string());
        let changeset = RequestFeedbackChangeset::new()
            .logid(&params.logid)
            .workspace_id(workspace_id)
            .organization_id(organization_id.map(|s| s.to_string()))
            .rating(params.rating)
            .comment(params.comment.clone())
            .tags(params.tags.clone())
            .model(chat_log.model.clone())
            .route_id(chat_log.route_id.clone())
            .provider_id(chat_log.provider_id.clone())
            .feedback_source(params.feedback_source.clone())
            .user_id(params.user_id.clone())
            .created_by(&actor_id, ActorType::User);

        // Submit feedback (upsert)
        let id = self.feedback_store.submit(changeset).await?;

        // Return the created/updated feedback
        Ok(FeedbackInfo {
            id,
            logid: params.logid,
            rating: params.rating,
            rating_label: if params.rating > 0 {
                "positive".to_string()
            } else {
                "negative".to_string()
            },
            comment: params.comment,
            tags: params.tags,
            model: chat_log.model,
            route_id: chat_log.route_id,
            provider_id: chat_log.provider_id,
            feedback_source: params.feedback_source,
            user_id: params.user_id,
            created_at: Utc::now(),
        })
    }

    /// Get feedback for a specific request.
    pub async fn get_feedback(
        &self,
        logid: &str,
        workspace_id: &str,
    ) -> ConsoleResult<Option<FeedbackInfo>> {
        let feedback = self.feedback_store.get_by_logid(logid, workspace_id).await?;

        Ok(feedback.map(|f| FeedbackInfo {
            id: f.id,
            logid: f.logid,
            rating: f.rating,
            rating_label: if f.rating > 0 {
                "positive".to_string()
            } else {
                "negative".to_string()
            },
            comment: f.comment,
            tags: f.tags,
            model: f.model,
            route_id: f.route_id,
            provider_id: f.provider_id,
            feedback_source: f.feedback_source,
            user_id: f.user_id,
            created_at: f.created_at,
        }))
    }

    /// List feedback for a workspace.
    pub async fn list_feedback(
        &self,
        workspace_id: &str,
        query: ListFeedbackQuery,
    ) -> ConsoleResult<PaginatedFeedback> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);
        let offset = (page - 1) * per_page;

        let store_query = FeedbackQuery {
            workspace_id: Some(workspace_id.to_string()),
            logid: None,
            rating: query.rating,
            model: query.model,
            route_id: query.route_id,
            provider_id: query.provider_id,
            start_time: query.start_time,
            end_time: query.end_time,
            limit: Some(per_page),
            offset: Some(offset),
        };

        let items = self.feedback_store.list(store_query.clone()).await?;

        let total = self
            .feedback_store
            .count(FeedbackQuery {
                workspace_id: Some(workspace_id.to_string()),
                rating: query.rating,
                start_time: query.start_time,
                end_time: query.end_time,
                ..Default::default()
            })
            .await?;

        let total_pages = (total as f64 / per_page as f64).ceil() as i64;

        let items: Vec<FeedbackInfo> = items
            .into_iter()
            .map(|f| FeedbackInfo {
                id: f.id,
                logid: f.logid,
                rating: f.rating,
                rating_label: if f.rating > 0 {
                    "positive".to_string()
                } else {
                    "negative".to_string()
                },
                comment: f.comment,
                tags: f.tags,
                model: f.model,
                route_id: f.route_id,
                provider_id: f.provider_id,
                feedback_source: f.feedback_source,
                user_id: f.user_id,
                created_at: f.created_at,
            })
            .collect();

        Ok(PaginatedFeedback {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get feedback statistics.
    pub async fn get_stats(
        &self,
        workspace_id: &str,
        query: FeedbackStatsQuery,
    ) -> ConsoleResult<FeedbackSummary> {
        let now = Utc::now();
        let start_time = query
            .start_time
            .unwrap_or_else(|| now - chrono::Duration::days(30));
        let end_time = query.end_time.unwrap_or(now);

        // Get overall summary
        let summary = self
            .feedback_store
            .summary(workspace_id, start_time, end_time)
            .await?;

        // Get breakdown by group
        let group_by = match query.group_by.as_deref() {
            Some("model") => FeedbackStatsGroupBy::Model,
            Some("route") => FeedbackStatsGroupBy::Route,
            Some("provider") => FeedbackStatsGroupBy::Provider,
            Some("hour") => FeedbackStatsGroupBy::Hour,
            _ => FeedbackStatsGroupBy::Day,
        };

        let breakdown = self
            .feedback_store
            .stats(workspace_id, start_time, end_time, group_by)
            .await?;

        let breakdown: Vec<FeedbackStatsInfo> = breakdown
            .into_iter()
            .map(|s| FeedbackStatsInfo {
                group_value: s.group_value,
                total_count: s.total_count,
                positive_count: s.positive_count,
                negative_count: s.negative_count,
                satisfaction_rate: s.satisfaction_rate,
            })
            .collect();

        Ok(FeedbackSummary {
            total_count: summary.total_count,
            positive_count: summary.positive_count,
            negative_count: summary.negative_count,
            satisfaction_rate: summary.satisfaction_rate,
            breakdown,
        })
    }

    /// Delete feedback for a request.
    pub async fn delete_feedback(
        &self,
        logid: &str,
        workspace_id: &str,
        user_id: &str,
    ) -> ConsoleResult<bool> {
        Ok(self
            .feedback_store
            .delete(logid, workspace_id, user_id, ActorType::User)
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_feedback_query_defaults() {
        let query = ListFeedbackQuery::default();
        assert!(query.rating.is_none());
        assert!(query.model.is_none());
        assert!(query.page.is_none());
    }

    #[test]
    fn test_feedback_stats_query_defaults() {
        let query = FeedbackStatsQuery::default();
        assert!(query.start_time.is_none());
        assert!(query.group_by.is_none());
    }
}
