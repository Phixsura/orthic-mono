//! Feedback storage operations with full audit trail.
//!
//! Provides storage for user feedback on LLM responses (Helicone-style).
//! All changes are tracked in request_feedback_history for compliance.

use crate::models::{
    ActorType, RequestFeedback, RequestFeedbackChangeset, RequestFeedbackHistory,
    RequestFeedbackHistoryChangeset,
};
use crate::{DbPool, StorageError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Storage operations for request feedback.
#[derive(Clone)]
pub struct FeedbackStore {
    pool: DbPool,
}

/// Query parameters for listing feedback.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FeedbackQuery {
    pub workspace_id: Option<String>,
    pub logid: Option<String>,
    pub rating: Option<i16>,
    pub model: Option<String>,
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Aggregated feedback statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackStats {
    pub group_value: Option<String>,
    pub total_count: i64,
    pub positive_count: i64,
    pub negative_count: i64,
    pub satisfaction_rate: f64, // positive / total
}

/// Group by options for feedback stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackStatsGroupBy {
    Model,
    Route,
    Provider,
    Day,
    Hour,
}

/// Query parameters for listing feedback history.
#[derive(Debug, Clone, Default)]
pub struct FeedbackHistoryQuery {
    pub feedback_id: Option<i64>,
    pub workspace_id: Option<String>,
    pub operation: Option<String>,
    pub changed_by_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl FeedbackStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Submit feedback for a request with full audit trail.
    /// Uses ON CONFLICT to update if feedback already exists for this logid+workspace.
    /// On update, saves previous version to history table.
    pub async fn submit(&self, entry: RequestFeedbackChangeset) -> Result<i64, StorageError> {
        // Validate required fields
        let logid = entry
            .logid
            .as_ref()
            .ok_or_else(|| StorageError::Invalid("logid is required".to_string()))?;
        let workspace_id = entry
            .workspace_id
            .as_ref()
            .ok_or_else(|| StorageError::Invalid("workspace_id is required".to_string()))?;
        let rating = entry
            .rating
            .ok_or_else(|| StorageError::Invalid("rating is required".to_string()))?;
        let created_by_id = entry
            .created_by_id
            .as_ref()
            .ok_or_else(|| StorageError::Invalid("created_by_id is required".to_string()))?;
        let created_by_type = entry
            .created_by_type
            .as_ref()
            .ok_or_else(|| StorageError::Invalid("created_by_type is required".to_string()))?;

        // Check if feedback already exists
        let existing = self.get_by_logid(logid, workspace_id).await?;

        if let Some(ref old) = existing {
            // Save to history before update
            let actor_type = created_by_type
                .parse()
                .map_err(|_| StorageError::Invalid("invalid actor type".into()))?;
            self.save_history(
                RequestFeedbackHistoryChangeset::from_feedback(
                    old,
                    "update",
                    created_by_id,
                    actor_type,
                )
                .with_changed_fields(self.detect_changes(old, &entry)),
            )
            .await?;
        }

        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO request_feedback
                (logid, workspace_id, organization_id, api_key_id,
                 rating, comment, tags, model, route_id, provider_id,
                 feedback_source, user_id, end_user_id,
                 created_by_id, created_by_type, version)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, 1)
            ON CONFLICT (logid, workspace_id) DO UPDATE SET
                rating = EXCLUDED.rating,
                comment = EXCLUDED.comment,
                tags = EXCLUDED.tags,
                feedback_source = EXCLUDED.feedback_source,
                user_id = EXCLUDED.user_id,
                end_user_id = EXCLUDED.end_user_id,
                updated_by_id = EXCLUDED.created_by_id,
                updated_by_type = EXCLUDED.created_by_type,
                updated_at = NOW(),
                version = request_feedback.version + 1
            RETURNING id
            "#,
        )
        .bind(logid)
        .bind(workspace_id)
        .bind(entry.organization_id.flatten())
        .bind(entry.api_key_id.flatten())
        .bind(rating)
        .bind(entry.comment.flatten())
        .bind(entry.tags.flatten())
        .bind(entry.model.flatten())
        .bind(entry.route_id.flatten())
        .bind(entry.provider_id.flatten())
        .bind(entry.feedback_source.flatten())
        .bind(entry.user_id.flatten())
        .bind(entry.end_user_id.flatten())
        .bind(created_by_id)
        .bind(created_by_type)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.0)
    }

    /// Detect which fields changed between old and new.
    fn detect_changes(&self, old: &RequestFeedback, new: &RequestFeedbackChangeset) -> Vec<String> {
        let mut changed = Vec::new();

        if let Some(rating) = new.rating {
            if rating != old.rating {
                changed.push("rating".to_string());
            }
        }
        if let Some(Some(ref comment)) = new.comment {
            if old.comment.as_ref() != Some(comment) {
                changed.push("comment".to_string());
            }
        }
        if let Some(Some(ref tags)) = new.tags {
            if old.tags.as_ref() != Some(tags) {
                changed.push("tags".to_string());
            }
        }
        if let Some(Some(ref end_user_id)) = new.end_user_id {
            if old.end_user_id.as_ref() != Some(end_user_id) {
                changed.push("end_user_id".to_string());
            }
        }

        changed
    }

    /// Save feedback history entry.
    async fn save_history(
        &self,
        entry: RequestFeedbackHistoryChangeset,
    ) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO request_feedback_history
                (feedback_id, logid, workspace_id, organization_id, api_key_id,
                 rating, comment, tags, model, route_id, provider_id,
                 feedback_source, user_id, end_user_id, version,
                 operation, changed_by_id, changed_by_type, change_reason, changed_fields)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20)
            RETURNING id
            "#,
        )
        .bind(entry.feedback_id)
        .bind(&entry.logid)
        .bind(&entry.workspace_id)
        .bind(&entry.organization_id)
        .bind(&entry.api_key_id)
        .bind(entry.rating)
        .bind(&entry.comment)
        .bind(&entry.tags)
        .bind(&entry.model)
        .bind(&entry.route_id)
        .bind(&entry.provider_id)
        .bind(&entry.feedback_source)
        .bind(&entry.user_id)
        .bind(&entry.end_user_id)
        .bind(entry.version)
        .bind(&entry.operation)
        .bind(&entry.changed_by_id)
        .bind(&entry.changed_by_type)
        .bind(&entry.change_reason)
        .bind(&entry.changed_fields)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.0)
    }

    /// Get feedback by logid for a specific workspace.
    pub async fn get_by_logid(
        &self,
        logid: &str,
        workspace_id: &str,
    ) -> Result<Option<RequestFeedback>, StorageError> {
        let result = sqlx::query_as::<_, RequestFeedback>(
            r#"
            SELECT id, logid, workspace_id, organization_id, api_key_id,
                   rating, comment, tags, model, route_id, provider_id,
                   feedback_source, user_id, end_user_id,
                   version, created_by_id, created_by_type, updated_by_id, updated_by_type,
                   created_at, updated_at
            FROM request_feedback
            WHERE logid = $1 AND workspace_id = $2
            "#,
        )
        .bind(logid)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(result)
    }

    /// List feedback with optional filters.
    pub async fn list(&self, query: FeedbackQuery) -> Result<Vec<RequestFeedback>, StorageError> {
        let limit = query.limit.unwrap_or(100).min(1000);
        let offset = query.offset.unwrap_or(0);

        let mut sql = String::from(
            r#"
            SELECT id, logid, workspace_id, organization_id, api_key_id,
                   rating, comment, tags, model, route_id, provider_id,
                   feedback_source, user_id, end_user_id,
                   version, created_by_id, created_by_type, updated_by_id, updated_by_type,
                   created_at, updated_at
            FROM request_feedback
            WHERE 1=1
            "#,
        );

        let mut param_idx = 1;
        let mut bindings: Vec<QueryBinding> = Vec::new();

        if let Some(ref v) = query.workspace_id {
            sql.push_str(&format!(" AND workspace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.logid {
            sql.push_str(&format!(" AND logid = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(v) = query.rating {
            sql.push_str(&format!(" AND rating = ${param_idx}"));
            bindings.push(QueryBinding::SmallInt(v));
            param_idx += 1;
        }

        if let Some(ref v) = query.model {
            sql.push_str(&format!(" AND model = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.route_id {
            sql.push_str(&format!(" AND route_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.provider_id {
            sql.push_str(&format!(" AND provider_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(v) = query.start_time {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.end_time {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            let _ = param_idx;
        }

        sql.push_str(" ORDER BY created_at DESC");
        sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));

        let mut sqlx_query = sqlx::query_as::<_, RequestFeedback>(&sql);
        for binding in bindings {
            sqlx_query = match binding {
                QueryBinding::String(v) => sqlx_query.bind(v),
                QueryBinding::DateTime(v) => sqlx_query.bind(v),
                QueryBinding::SmallInt(v) => sqlx_query.bind(v),
                QueryBinding::BigInt(v) => sqlx_query.bind(v),
            };
        }

        sqlx_query.fetch_all(&self.pool).await.map_err(Into::into)
    }

    /// Count feedback matching the query.
    pub async fn count(&self, query: FeedbackQuery) -> Result<i64, StorageError> {
        let mut sql = String::from("SELECT COUNT(*) FROM request_feedback WHERE 1=1");

        let mut param_idx = 1;
        let mut bindings: Vec<QueryBinding> = Vec::new();

        if let Some(ref v) = query.workspace_id {
            sql.push_str(&format!(" AND workspace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(v) = query.rating {
            sql.push_str(&format!(" AND rating = ${param_idx}"));
            bindings.push(QueryBinding::SmallInt(v));
            param_idx += 1;
        }

        if let Some(v) = query.start_time {
            sql.push_str(&format!(" AND created_at >= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.end_time {
            sql.push_str(&format!(" AND created_at <= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            let _ = param_idx;
        }

        let mut sqlx_query = sqlx::query_as::<_, (i64,)>(&sql);
        for binding in bindings {
            sqlx_query = match binding {
                QueryBinding::String(v) => sqlx_query.bind(v),
                QueryBinding::DateTime(v) => sqlx_query.bind(v),
                QueryBinding::SmallInt(v) => sqlx_query.bind(v),
                QueryBinding::BigInt(v) => sqlx_query.bind(v),
            };
        }

        let row = sqlx_query.fetch_one(&self.pool).await?;
        Ok(row.0)
    }

    /// Get aggregated feedback statistics.
    pub async fn stats(
        &self,
        workspace_id: &str,
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
        group_by: FeedbackStatsGroupBy,
    ) -> Result<Vec<FeedbackStats>, StorageError> {
        let group_column = match group_by {
            FeedbackStatsGroupBy::Model => "model",
            FeedbackStatsGroupBy::Route => "route_id",
            FeedbackStatsGroupBy::Provider => "provider_id",
            FeedbackStatsGroupBy::Day => "date_trunc('day', created_at)",
            FeedbackStatsGroupBy::Hour => "date_trunc('hour', created_at)",
        };

        let select_group = match group_by {
            FeedbackStatsGroupBy::Day | FeedbackStatsGroupBy::Hour => {
                format!("{group_column}::text as group_value")
            }
            _ => format!("{group_column} as group_value"),
        };

        let sql = format!(
            r#"
            SELECT
                {select_group},
                COUNT(*) as total_count,
                COUNT(*) FILTER (WHERE rating > 0) as positive_count,
                COUNT(*) FILTER (WHERE rating < 0) as negative_count,
                CASE
                    WHEN COUNT(*) > 0 THEN
                        COUNT(*) FILTER (WHERE rating > 0)::float / COUNT(*)::float
                    ELSE 0.0
                END as satisfaction_rate
            FROM request_feedback
            WHERE workspace_id = $1
              AND created_at >= $2
              AND created_at <= $3
            GROUP BY {group_column}
            ORDER BY total_count DESC
            "#
        );

        let rows: Vec<FeedbackStats> = sqlx::query_as(&sql)
            .bind(workspace_id)
            .bind(start_time)
            .bind(end_time)
            .fetch_all(&self.pool)
            .await?;

        Ok(rows)
    }

    /// Get overall feedback summary for a workspace.
    pub async fn summary(
        &self,
        workspace_id: &str,
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
    ) -> Result<FeedbackStats, StorageError> {
        let row: FeedbackStats = sqlx::query_as(
            r#"
            SELECT
                NULL::text as group_value,
                COUNT(*) as total_count,
                COUNT(*) FILTER (WHERE rating > 0) as positive_count,
                COUNT(*) FILTER (WHERE rating < 0) as negative_count,
                CASE
                    WHEN COUNT(*) > 0 THEN
                        COUNT(*) FILTER (WHERE rating > 0)::float / COUNT(*)::float
                    ELSE 0.0
                END as satisfaction_rate
            FROM request_feedback
            WHERE workspace_id = $1
              AND created_at >= $2
              AND created_at <= $3
            "#,
        )
        .bind(workspace_id)
        .bind(start_time)
        .bind(end_time)
        .fetch_one(&self.pool)
        .await?;

        Ok(row)
    }

    /// Delete feedback by logid for a workspace with audit trail.
    pub async fn delete(
        &self,
        logid: &str,
        workspace_id: &str,
        deleted_by_id: &str,
        deleted_by_type: ActorType,
    ) -> Result<bool, StorageError> {
        // Get existing feedback first for history
        let existing = self.get_by_logid(logid, workspace_id).await?;

        if let Some(ref old) = existing {
            // Save to history before delete
            self.save_history(RequestFeedbackHistoryChangeset::from_feedback(
                old,
                "delete",
                deleted_by_id,
                deleted_by_type,
            ))
            .await?;
        }

        let result = sqlx::query(
            r#"
            DELETE FROM request_feedback
            WHERE logid = $1 AND workspace_id = $2
            "#,
        )
        .bind(logid)
        .bind(workspace_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Get feedback history for a specific feedback record.
    pub async fn get_history(
        &self,
        feedback_id: i64,
    ) -> Result<Vec<RequestFeedbackHistory>, StorageError> {
        let rows = sqlx::query_as::<_, RequestFeedbackHistory>(
            r#"
            SELECT id, feedback_id, logid, workspace_id, organization_id, api_key_id,
                   rating, comment, tags, model, route_id, provider_id,
                   feedback_source, user_id, end_user_id, version,
                   operation, changed_by_id, changed_by_type, changed_at, change_reason, changed_fields
            FROM request_feedback_history
            WHERE feedback_id = $1
            ORDER BY version DESC
            "#,
        )
        .bind(feedback_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }

    /// List feedback history with filters for audit queries.
    pub async fn list_history(
        &self,
        query: FeedbackHistoryQuery,
    ) -> Result<Vec<RequestFeedbackHistory>, StorageError> {
        let limit = query.limit.unwrap_or(100).min(1000);
        let offset = query.offset.unwrap_or(0);

        let mut sql = String::from(
            r#"
            SELECT id, feedback_id, logid, workspace_id, organization_id, api_key_id,
                   rating, comment, tags, model, route_id, provider_id,
                   feedback_source, user_id, end_user_id, version,
                   operation, changed_by_id, changed_by_type, changed_at, change_reason, changed_fields
            FROM request_feedback_history
            WHERE 1=1
            "#,
        );

        let mut param_idx = 1;
        let mut bindings: Vec<QueryBinding> = Vec::new();

        if let Some(v) = query.feedback_id {
            sql.push_str(&format!(" AND feedback_id = ${param_idx}"));
            bindings.push(QueryBinding::BigInt(v));
            param_idx += 1;
        }

        if let Some(ref v) = query.workspace_id {
            sql.push_str(&format!(" AND workspace_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.operation {
            sql.push_str(&format!(" AND operation = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(ref v) = query.changed_by_id {
            sql.push_str(&format!(" AND changed_by_id = ${param_idx}"));
            bindings.push(QueryBinding::String(v.clone()));
            param_idx += 1;
        }

        if let Some(v) = query.start_time {
            sql.push_str(&format!(" AND changed_at >= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            param_idx += 1;
        }

        if let Some(v) = query.end_time {
            sql.push_str(&format!(" AND changed_at <= ${param_idx}"));
            bindings.push(QueryBinding::DateTime(v));
            let _ = param_idx;
        }

        sql.push_str(" ORDER BY changed_at DESC");
        sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));

        let mut sqlx_query = sqlx::query_as::<_, RequestFeedbackHistory>(&sql);
        for binding in bindings {
            sqlx_query = match binding {
                QueryBinding::String(v) => sqlx_query.bind(v),
                QueryBinding::DateTime(v) => sqlx_query.bind(v),
                QueryBinding::SmallInt(v) => sqlx_query.bind(v),
                QueryBinding::BigInt(v) => sqlx_query.bind(v),
            };
        }

        sqlx_query.fetch_all(&self.pool).await.map_err(Into::into)
    }
}

// Helper enum for dynamic query binding
enum QueryBinding {
    String(String),
    DateTime(DateTime<Utc>),
    SmallInt(i16),
    BigInt(i64),
}

// Implement FromRow for FeedbackStats
impl<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> for FeedbackStats {
    fn from_row(row: &'r sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self {
            group_value: row.try_get("group_value")?,
            total_count: row.try_get("total_count")?,
            positive_count: row.try_get("positive_count")?,
            negative_count: row.try_get("negative_count")?,
            satisfaction_rate: row.try_get("satisfaction_rate")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feedback_query_defaults() {
        let query = FeedbackQuery::default();
        assert!(query.workspace_id.is_none());
        assert!(query.rating.is_none());
        assert!(query.limit.is_none());
    }

    #[test]
    fn test_feedback_changeset_builder() {
        let entry = RequestFeedbackChangeset::new()
            .logid("log_12345678901234567890123456789012")
            .workspace_id("ws_test")
            .rating(1)
            .comment(Some("Great response!".to_string()))
            .tags(Some(vec!["accurate".to_string(), "helpful".to_string()]))
            .created_by("api_key_123", ActorType::ApiKey);

        assert_eq!(
            entry.logid,
            Some("log_12345678901234567890123456789012".to_string())
        );
        assert_eq!(entry.workspace_id, Some("ws_test".to_string()));
        assert_eq!(entry.rating, Some(1));
        assert_eq!(entry.created_by_id, Some("api_key_123".to_string()));
        assert_eq!(entry.created_by_type, Some("api_key".to_string()));
    }
}
