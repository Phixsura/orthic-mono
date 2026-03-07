//! Session storage operations.
//!
//! CRUD for LLM conversation sessions (lm_sessions table).
//! Sessions track multi-turn conversations with lifecycle management.

use crate::models::{
    ChatLog, LmSession, LmSessionChangeset, SessionMessage, SessionMessageChangeset,
};
use crate::{DbPool, StorageError};
use chrono::{DateTime, Utc};

/// Storage operations for LLM sessions.
#[derive(Clone)]
pub struct SessionStore {
    pool: DbPool,
}

impl SessionStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Create a new session.
    pub async fn create(&self, cs: LmSessionChangeset) -> Result<LmSession, StorageError> {
        sqlx::query_as::<_, LmSession>(
            r#"
            INSERT INTO lm_sessions
                (id, workspace_id, organization_id, api_key_id, model,
                 status, max_turns, current_turn, last_response_id,
                 system_prompt, metadata, expires_at,
                 managed_context, max_context_tokens)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING *
            "#,
        )
        .bind(&cs.id)
        .bind(&cs.workspace_id)
        .bind(&cs.organization_id)
        .bind(&cs.api_key_id)
        .bind(&cs.model)
        .bind(cs.status.as_deref().unwrap_or("active"))
        .bind(cs.max_turns.unwrap_or(Some(100)))
        .bind(cs.current_turn.unwrap_or(0))
        .bind(&cs.last_response_id)
        .bind(&cs.system_prompt)
        .bind(&cs.metadata)
        .bind(cs.expires_at)
        .bind(cs.managed_context.unwrap_or(false))
        .bind(cs.max_context_tokens)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get a session by ID.
    pub async fn get(&self, id: &str) -> Result<LmSession, StorageError> {
        sqlx::query_as::<_, LmSession>("SELECT * FROM lm_sessions WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("session: {id}")))
    }

    /// Get an active session by ID (status = 'active' and not expired).
    pub async fn get_active(&self, id: &str) -> Result<LmSession, StorageError> {
        sqlx::query_as::<_, LmSession>(
            r#"
            SELECT * FROM lm_sessions
            WHERE id = $1 AND status = 'active'
              AND (expires_at IS NULL OR expires_at > NOW())
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("active session: {id}")))
    }

    /// List sessions for a workspace with optional filters.
    pub async fn list(
        &self,
        workspace_id: &str,
        status: Option<&str>,
        model: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<LmSession>, StorageError> {
        // Build WHERE clause dynamically
        let mut sql = String::from("SELECT * FROM lm_sessions WHERE workspace_id = $1");
        let mut param_idx = 2u32;

        if status.is_some() {
            sql.push_str(&format!(" AND status = ${param_idx}"));
            param_idx += 1;
        }
        if model.is_some() {
            sql.push_str(&format!(" AND model = ${param_idx}"));
            param_idx += 1;
        }
        sql.push_str(&format!(
            " ORDER BY updated_at DESC LIMIT ${param_idx} OFFSET ${}",
            param_idx + 1
        ));

        let mut query = sqlx::query_as::<_, LmSession>(&sql).bind(workspace_id);
        if let Some(status) = status {
            query = query.bind(status);
        }
        if let Some(model) = model {
            query = query.bind(model);
        }
        query = query.bind(limit.min(100)).bind(offset);

        query.fetch_all(&self.pool).await.map_err(Into::into)
    }

    /// Count sessions for a workspace with optional filters.
    pub async fn count(
        &self,
        workspace_id: &str,
        status: Option<&str>,
        model: Option<&str>,
    ) -> Result<i64, StorageError> {
        let mut sql = String::from("SELECT COUNT(*) FROM lm_sessions WHERE workspace_id = $1");
        let mut param_idx = 2u32;

        if status.is_some() {
            sql.push_str(&format!(" AND status = ${param_idx}"));
            param_idx += 1;
        }
        if model.is_some() {
            sql.push_str(&format!(" AND model = ${param_idx}"));
            param_idx += 1;
        }
        let _ = param_idx; // suppress unused warning

        let mut query = sqlx::query_as::<_, (i64,)>(&sql).bind(workspace_id);
        if let Some(status) = status {
            query = query.bind(status);
        }
        if let Some(model) = model {
            query = query.bind(model);
        }

        let row = query.fetch_one(&self.pool).await?;
        Ok(row.0)
    }

    /// Update a session.
    pub async fn update(
        &self,
        id: &str,
        cs: LmSessionChangeset,
    ) -> Result<LmSession, StorageError> {
        // Build SET clause dynamically
        let mut sets = Vec::new();
        let mut param_idx = 2u32; // $1 is id

        if cs.model.is_some() {
            sets.push(format!("model = ${param_idx}"));
            param_idx += 1;
        }
        if cs.status.is_some() {
            sets.push(format!("status = ${param_idx}"));
            param_idx += 1;
        }
        if cs.max_turns.is_some() {
            sets.push(format!("max_turns = ${param_idx}"));
            param_idx += 1;
        }
        if cs.last_response_id.is_some() {
            sets.push(format!("last_response_id = ${param_idx}"));
            param_idx += 1;
        }
        if cs.system_prompt.is_some() {
            sets.push(format!("system_prompt = ${param_idx}"));
            param_idx += 1;
        }
        if cs.metadata.is_some() {
            sets.push(format!("metadata = ${param_idx}"));
            param_idx += 1;
        }
        if cs.current_turn.is_some() {
            sets.push(format!("current_turn = ${param_idx}"));
            param_idx += 1;
        }
        if cs.expires_at.is_some() {
            sets.push(format!("expires_at = ${param_idx}"));
            param_idx += 1;
        }
        if cs.managed_context.is_some() {
            sets.push(format!("managed_context = ${param_idx}"));
            param_idx += 1;
        }
        if cs.max_context_tokens.is_some() {
            sets.push(format!("max_context_tokens = ${param_idx}"));
            param_idx += 1;
        }
        let _ = param_idx; // suppress unused warning

        if sets.is_empty() {
            return self.get(id).await;
        }

        sets.push("updated_at = NOW()".to_string());
        let sql = format!(
            "UPDATE lm_sessions SET {} WHERE id = $1 RETURNING *",
            sets.join(", ")
        );

        let mut query = sqlx::query_as::<_, LmSession>(&sql).bind(id);

        if let Some(ref v) = cs.model {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.status {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.max_turns {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.last_response_id {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.system_prompt {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.metadata {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.current_turn {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.expires_at {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.managed_context {
            query = query.bind(v);
        }
        if let Some(ref v) = cs.max_context_tokens {
            query = query.bind(v);
        }

        query
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("session: {id}")))
    }

    /// Conditionally archive a session only if it never completed a turn.
    ///
    /// Returns Ok(true) if the session was archived, Ok(false) if a concurrent
    /// request already incremented the turn (session preserved).
    pub async fn delete_if_unused(&self, id: &str) -> Result<bool, StorageError> {
        let mut tx = self.pool.begin().await?;

        let result = sqlx::query(
            "UPDATE lm_sessions SET status = 'archived', updated_at = NOW() \
             WHERE id = $1 AND current_turn = 0",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() == 0 {
            // Session already used by a concurrent request — leave it alone
            tx.rollback().await?;
            return Ok(false);
        }

        sqlx::query("DELETE FROM session_messages WHERE session_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(true)
    }

    /// Soft-delete a session (set status to 'archived') and remove its messages.
    pub async fn delete(&self, id: &str) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;

        let result = sqlx::query(
            "UPDATE lm_sessions SET status = 'archived', updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("session: {id}")));
        }

        sqlx::query("DELETE FROM session_messages WHERE session_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(())
    }

    /// Atomically increment turn count and update last_response_id.
    ///
    /// The WHERE clause enforces max_turns atomically: if the session has
    /// reached its limit, the UPDATE matches zero rows and returns NotFound.
    /// This prevents TOCTOU races where concurrent requests bypass the limit.
    pub async fn increment_turn(
        &self,
        id: &str,
        response_id: &str,
    ) -> Result<LmSession, StorageError> {
        sqlx::query_as::<_, LmSession>(
            r#"
            UPDATE lm_sessions
            SET current_turn = current_turn + 1,
                last_response_id = $2,
                updated_at = NOW()
            WHERE id = $1
              AND (max_turns IS NULL OR current_turn < max_turns)
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(response_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!("session: {id} (may have reached max_turns)"))
        })
    }

    /// Expire stale sessions (active + past expires_at) and clean up their messages.
    pub async fn expire_stale(&self, before: DateTime<Utc>) -> Result<u64, StorageError> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            DELETE FROM session_messages
            WHERE session_id IN (
                SELECT id FROM lm_sessions
                WHERE status = 'active' AND expires_at IS NOT NULL AND expires_at < $1
            )
            "#,
        )
        .bind(before)
        .execute(&mut *tx)
        .await?;

        let result = sqlx::query(
            r#"
            UPDATE lm_sessions
            SET status = 'expired', updated_at = NOW()
            WHERE status = 'active' AND expires_at IS NOT NULL AND expires_at < $1
            "#,
        )
        .bind(before)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(result.rows_affected())
    }

    // ── Session message operations ──

    /// Insert a session message (user or assistant turn).
    ///
    /// Requires: `session_id`, `turn_index`, `role`, and `content`.
    pub async fn insert_message(
        &self,
        cs: SessionMessageChangeset,
    ) -> Result<SessionMessage, StorageError> {
        if cs.session_id.is_none()
            || cs.turn_index.is_none()
            || cs.role.is_none()
            || cs.content.is_none()
        {
            return Err(StorageError::Invalid(
                "session_id, turn_index, role, and content are required".into(),
            ));
        }
        sqlx::query_as::<_, SessionMessage>(
            r#"
            INSERT INTO session_messages
                (session_id, turn_index, role, sequence, content, name, token_count)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (session_id, turn_index, role, sequence) DO UPDATE
                SET content = EXCLUDED.content,
                    name = EXCLUDED.name,
                    token_count = EXCLUDED.token_count
            RETURNING *
            "#,
        )
        .bind(&cs.session_id)
        .bind(cs.turn_index)
        .bind(&cs.role)
        .bind(cs.sequence.unwrap_or(0))
        .bind(&cs.content)
        .bind(cs.name.unwrap_or(None))
        .bind(cs.token_count.unwrap_or(None))
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Load conversation history for a session, ordered chronologically.
    pub async fn get_history(
        &self,
        session_id: &str,
        limit: i64,
    ) -> Result<Vec<SessionMessage>, StorageError> {
        sqlx::query_as::<_, SessionMessage>(
            r#"
            SELECT id, session_id, turn_index, role, sequence, content, name, token_count, created_at
            FROM session_messages
            WHERE session_id = $1
            ORDER BY turn_index ASC,
                     CASE role WHEN 'system' THEN 0 WHEN 'user' THEN 1 ELSE 2 END,
                     sequence ASC
            LIMIT $2
            "#,
        )
        .bind(session_id)
        .bind(limit.min(2000))
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Load history with sliding window — keeps newest complete turns within token budget.
    ///
    /// Budget is computed per-turn to avoid splitting user/assistant pairs.
    /// The newest turn is always included; the budget applies to older turns only.
    ///
    /// # SQL strategy
    ///
    /// 1. `turn_totals` — aggregate token_count per turn (user + assistant).
    /// 2. `budgeted` — for each turn, compute the cumulative tokens of all
    ///    *older* turns (via `ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING`
    ///    in descending order). The newest turn gets cumsum = 0, guaranteeing
    ///    it is always included regardless of budget.
    /// 3. Filter turns where cumsum ≤ budget, then join back to get messages.
    /// 4. Order by turn_index ASC, role priority (system < user < assistant).
    pub async fn get_history_windowed(
        &self,
        session_id: &str,
        max_tokens: i32,
    ) -> Result<Vec<SessionMessage>, StorageError> {
        sqlx::query_as::<_, SessionMessage>(
            r#"
            WITH turn_totals AS (
                SELECT turn_index, SUM(COALESCE(token_count, 0)) AS turn_tokens
                FROM session_messages
                WHERE session_id = $1
                GROUP BY turn_index
            ),
            budgeted AS (
                SELECT turn_index,
                       COALESCE(SUM(turn_tokens) OVER (
                           ORDER BY turn_index DESC
                           ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING
                       ), 0) AS cumsum
                FROM turn_totals
            )
            SELECT m.id, m.session_id, m.turn_index, m.role, m.sequence, m.content, m.name, m.token_count, m.created_at
            FROM session_messages m
            JOIN budgeted b ON m.turn_index = b.turn_index
            WHERE b.cumsum <= $2 AND m.session_id = $1
            ORDER BY m.turn_index ASC,
                     CASE m.role WHEN 'system' THEN 0 WHEN 'user' THEN 1 ELSE 2 END,
                     m.sequence ASC
            "#,
        )
        .bind(session_id)
        .bind(max_tokens)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Atomically increment turn, update last_response_id, and accumulate token/cost stats.
    pub async fn increment_turn_with_stats(
        &self,
        id: &str,
        response_id: &str,
        input_tokens: i64,
        output_tokens: i64,
        cost_microcents: i64,
    ) -> Result<LmSession, StorageError> {
        sqlx::query_as::<_, LmSession>(
            r#"
            UPDATE lm_sessions
            SET current_turn = current_turn + 1,
                last_response_id = $2,
                total_input_tokens = total_input_tokens + GREATEST($3, 0),
                total_output_tokens = total_output_tokens + GREATEST($4, 0),
                total_cost_microcents = total_cost_microcents + GREATEST($5, 0),
                updated_at = NOW()
            WHERE id = $1
              AND (max_turns IS NULL OR current_turn < max_turns)
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(response_id)
        .bind(input_tokens)
        .bind(output_tokens)
        .bind(cost_microcents)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!("session: {id} (may have reached max_turns)"))
        })
    }

    /// Atomically store messages and increment turn within a single transaction.
    ///
    /// Ensures all-or-nothing semantics: either all messages are stored and the
    /// turn is incremented, or nothing changes.
    pub async fn finalize_turn(
        &self,
        messages: Vec<SessionMessageChangeset>,
        session_id: &str,
        response_id: &str,
        input_tokens: i64,
        output_tokens: i64,
        cost_microcents: i64,
    ) -> Result<LmSession, StorageError> {
        let mut tx = self.pool.begin().await?;

        for cs in messages {
            if cs.session_id.is_none()
                || cs.turn_index.is_none()
                || cs.role.is_none()
                || cs.content.is_none()
            {
                return Err(StorageError::Invalid(
                    "session_id, turn_index, role, and content are required".into(),
                ));
            }
            sqlx::query(
                r#"
                INSERT INTO session_messages
                    (session_id, turn_index, role, sequence, content, name, token_count)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                ON CONFLICT (session_id, turn_index, role, sequence) DO UPDATE
                    SET content = EXCLUDED.content,
                        name = EXCLUDED.name,
                        token_count = EXCLUDED.token_count
                "#,
            )
            .bind(&cs.session_id)
            .bind(cs.turn_index)
            .bind(&cs.role)
            .bind(cs.sequence.unwrap_or(0))
            .bind(&cs.content)
            .bind(cs.name.unwrap_or(None))
            .bind(cs.token_count.unwrap_or(None))
            .execute(&mut *tx)
            .await?;
        }

        let session = sqlx::query_as::<_, LmSession>(
            r#"
            UPDATE lm_sessions
            SET current_turn = current_turn + 1,
                last_response_id = $2,
                total_input_tokens = total_input_tokens + GREATEST($3, 0),
                total_output_tokens = total_output_tokens + GREATEST($4, 0),
                total_cost_microcents = total_cost_microcents + GREATEST($5, 0),
                updated_at = NOW()
            WHERE id = $1
              AND (max_turns IS NULL OR current_turn < max_turns)
            RETURNING *
            "#,
        )
        .bind(session_id)
        .bind(response_id)
        .bind(input_tokens)
        .bind(output_tokens)
        .bind(cost_microcents)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!(
                "session: {session_id} (may have reached max_turns)"
            ))
        })?;

        tx.commit().await?;
        Ok(session)
    }

    /// Get chat log messages for a session, ordered chronologically.
    pub async fn get_messages(
        &self,
        session_id: &str,
        limit: i64,
    ) -> Result<Vec<ChatLog>, StorageError> {
        sqlx::query_as::<_, ChatLog>(
            r#"
            SELECT id, logid, api_key_id, workspace_id, organization_id,
                   model, provider, provider_id, route_id, is_streaming,
                   prompt_content, response_content, tools_used,
                   fallback_used, fallback_from_route_id,
                   tokens_in, tokens_out, tokens_total,
                   cost_microcents, latency_ms, ttft_ms,
                   status, status_code, error_message,
                   risk_level, risk_types, metadata,
                   trace_id, span_id, parent_span_id,
                   chain_hash, previous_hash,
                   session_id, response_id, previous_response_id, created_at
            FROM chat_logs
            WHERE session_id = $1
            ORDER BY created_at ASC
            LIMIT $2
            "#,
        )
        .bind(session_id)
        .bind(limit.min(1000))
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_changeset_builder() {
        let cs = LmSessionChangeset::new()
            .id("sess_test123")
            .workspace_id("ws_456")
            .organization_id("org_789")
            .status("active")
            .max_turns(Some(50))
            .model(Some("gpt-4o".to_string()));

        assert_eq!(cs.id, Some("sess_test123".to_string()));
        assert_eq!(cs.workspace_id, Some("ws_456".to_string()));
        assert_eq!(cs.organization_id, Some("org_789".to_string()));
        assert_eq!(cs.status, Some("active".to_string()));
        assert_eq!(cs.max_turns, Some(Some(50)));
        assert_eq!(cs.model, Some(Some("gpt-4o".to_string())));
    }

    #[test]
    fn test_session_changeset_defaults() {
        let cs = LmSessionChangeset::new();

        assert!(cs.id.is_none());
        assert!(cs.workspace_id.is_none());
        assert!(cs.organization_id.is_none());
        assert!(cs.status.is_none());
        assert!(cs.max_turns.is_none());
        assert!(cs.current_turn.is_none());
        assert!(cs.managed_context.is_none());
        assert!(cs.max_context_tokens.is_none());
    }

    #[test]
    fn test_session_changeset_managed_context() {
        let cs = LmSessionChangeset::new()
            .id("sess_managed")
            .workspace_id("ws_1")
            .organization_id("org_1")
            .status("active")
            .managed_context(true)
            .max_context_tokens(Some(128_000));

        assert_eq!(cs.managed_context, Some(true));
        assert_eq!(cs.max_context_tokens, Some(Some(128_000)));
    }

    #[test]
    fn test_session_message_changeset_builder() {
        let cs = SessionMessageChangeset::new()
            .session_id("sess_abc")
            .turn_index(2)
            .role("assistant")
            .content(serde_json::json!([{"type": "text", "text": "hello"}]))
            .token_count(Some(10));

        assert_eq!(cs.session_id, Some("sess_abc".to_string()));
        assert_eq!(cs.turn_index, Some(2));
        assert_eq!(cs.role, Some("assistant".to_string()));
        assert!(cs.content.is_some());
        assert_eq!(cs.token_count, Some(Some(10)));
    }
}
