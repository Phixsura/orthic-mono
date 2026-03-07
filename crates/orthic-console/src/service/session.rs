//! Session management service.

use crate::dto::session::{
    CreateSessionRequest, ListSessionsParams, SessionListResponse, SessionResponse,
};
use crate::error::ConsoleError;
use crate::service::map_storage_error;
use orthic_storage::{ChatLog, LmSessionChangeset, SessionMessage, SessionStore, Store};
use orthic_telemetry::debug_;

type ConsoleResult<T> = Result<T, ConsoleError>;

/// Discriminated union for session message results.
pub enum SessionMessages {
    /// Managed context sessions store messages in `session_messages` table.
    Managed(Vec<SessionMessage>),
    /// Legacy sessions use `chat_logs` for audit trail.
    Legacy(Vec<ChatLog>),
}

/// Session service.
#[derive(Clone)]
pub struct SessionService {
    session_store: SessionStore,
}

impl SessionService {
    pub fn new(store: Store) -> Self {
        Self {
            session_store: SessionStore::new(store.pool().clone()),
        }
    }

    /// Create a new session.
    pub async fn create(
        &self,
        workspace_id: &str,
        organization_id: &str,
        req: CreateSessionRequest,
    ) -> ConsoleResult<SessionResponse> {
        let id = format!("sess_{}", uuid::Uuid::new_v4());

        let expires_at = match req.expires_in_seconds {
            Some(secs) if secs <= 0 => {
                return Err(ConsoleError::validation_error(
                    "expires_in_seconds must be positive".to_string(),
                ));
            }
            Some(secs) => Some(chrono::Utc::now() + chrono::Duration::seconds(secs)),
            None => None,
        };

        if let Some(max_ctx) = req.max_context_tokens {
            if max_ctx <= 0 {
                return Err(ConsoleError::validation_error(
                    "max_context_tokens must be positive".to_string(),
                ));
            }
        }

        if let Some(max) = req.max_turns {
            if max <= 0 {
                return Err(ConsoleError::validation_error(
                    "max_turns must be positive".to_string(),
                ));
            }
        }

        let mut cs = LmSessionChangeset::new()
            .id(&id)
            .workspace_id(workspace_id)
            .organization_id(organization_id)
            .status("active")
            .model(req.model)
            .system_prompt(req.system_prompt)
            .metadata(req.metadata)
            .expires_at(expires_at)
            .managed_context(req.managed_context.unwrap_or(false));
        // Only set max_turns/max_context_tokens when explicitly provided,
        // letting session_store.create() apply defaults.
        if let Some(mt) = req.max_turns {
            cs = cs.max_turns(Some(mt));
        }
        if let Some(mct) = req.max_context_tokens {
            cs = cs.max_context_tokens(Some(mct));
        }

        debug_!(session_id = %id, workspace_id = %workspace_id, "creating session");

        let session = self
            .session_store
            .create(cs)
            .await
            .map_err(map_storage_error)?;
        Ok(SessionResponse::from(session))
    }

    /// Get a session by ID.
    pub async fn get(&self, workspace_id: &str, id: &str) -> ConsoleResult<SessionResponse> {
        let session = self
            .session_store
            .get(id)
            .await
            .map_err(map_storage_error)?;
        if session.workspace_id != workspace_id {
            return Err(ConsoleError::not_found(&format!("session: {id}")));
        }
        Ok(SessionResponse::from(session))
    }

    /// List sessions for a workspace.
    pub async fn list(
        &self,
        workspace_id: &str,
        params: ListSessionsParams,
    ) -> ConsoleResult<SessionListResponse> {
        let limit = params.limit.unwrap_or(20).clamp(1, 100);
        let offset = params.offset.unwrap_or(0).max(0);

        let total = self
            .session_store
            .count(
                workspace_id,
                params.status.as_deref(),
                params.model.as_deref(),
            )
            .await
            .map_err(map_storage_error)?;

        let sessions = self
            .session_store
            .list(
                workspace_id,
                params.status.as_deref(),
                params.model.as_deref(),
                limit,
                offset,
            )
            .await
            .map_err(map_storage_error)?;

        let data = sessions.into_iter().map(SessionResponse::from).collect();

        Ok(SessionListResponse {
            data,
            total,
            limit,
            offset,
        })
    }

    /// Soft-delete a session.
    pub async fn delete(&self, workspace_id: &str, id: &str) -> ConsoleResult<()> {
        // Verify workspace ownership
        let session = self
            .session_store
            .get(id)
            .await
            .map_err(map_storage_error)?;
        if session.workspace_id != workspace_id {
            return Err(ConsoleError::not_found(&format!("session: {id}")));
        }

        self.session_store
            .delete(id)
            .await
            .map_err(map_storage_error)?;
        Ok(())
    }

    /// Get messages for a session.
    ///
    /// Routes to `session_messages` (managed context) or `chat_logs` (legacy).
    pub async fn get_messages(
        &self,
        workspace_id: &str,
        session_id: &str,
        limit: Option<i64>,
    ) -> ConsoleResult<SessionMessages> {
        // Verify workspace ownership
        let session = self
            .session_store
            .get(session_id)
            .await
            .map_err(map_storage_error)?;
        if session.workspace_id != workspace_id {
            return Err(ConsoleError::not_found(&format!("session: {session_id}")));
        }

        let limit = limit.unwrap_or(100).clamp(1, 1000);

        if session.managed_context {
            let msgs = self
                .session_store
                .get_history(session_id, limit)
                .await
                .map_err(map_storage_error)?;
            Ok(SessionMessages::Managed(msgs))
        } else {
            let logs = self
                .session_store
                .get_messages(session_id, limit)
                .await
                .map_err(map_storage_error)?;
            Ok(SessionMessages::Legacy(logs))
        }
    }
}
