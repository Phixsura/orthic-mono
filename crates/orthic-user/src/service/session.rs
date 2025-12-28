//! Session management service.
//!
//! Handles session operations: list, revoke.

use std::sync::Arc;

use crate::auth::SessionService;
use crate::dto::{ListSessionsDto, ListSessionsResultDto, RevokeSessionDto, SessionInfoDto};
use crate::error::AuthError;
use crate::store::{ListSessionsOptions, SessionStore};

/// Session management service.
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct SessionManagementService {
    session_store: Arc<dyn SessionStore>,
    session_service: Arc<SessionService>,
}

impl SessionManagementService {
    /// Create a new session management service.
    pub fn new(session_store: Arc<dyn SessionStore>, session_service: Arc<SessionService>) -> Self {
        Self {
            session_store,
            session_service,
        }
    }

    /// List user sessions.
    pub async fn list_sessions(
        &self,
        req: ListSessionsDto,
    ) -> Result<ListSessionsResultDto, AuthError> {
        let sessions = self
            .session_store
            .list(ListSessionsOptions {
                user_id: Some(req.user_id.clone()),
                include_revoked: false,
                include_expired: false,
            })
            .await?;

        let current_session_id = req.current_session_id.as_deref().unwrap_or("");
        let session_infos: Vec<SessionInfoDto> = sessions
            .into_iter()
            .map(|s| SessionInfoDto::from_session(s, current_session_id))
            .collect();

        Ok(ListSessionsResultDto {
            sessions: session_infos,
        })
    }

    /// Revoke a session.
    pub async fn revoke_session(&self, req: RevokeSessionDto) -> Result<(), AuthError> {
        // Verify session belongs to user
        let session = self
            .session_store
            .get_by_id(&req.session_id)
            .await?
            .ok_or_else(|| AuthError::SessionNotFound(req.session_id.clone()))?;

        if session.user_id != req.user_id {
            return Err(AuthError::Internal(
                "Cannot revoke session belonging to another user".to_string(),
            ));
        }

        // Revoke session
        self.session_service.revoke_session(&req.session_id).await?;

        Ok(())
    }
}

impl Clone for SessionManagementService {
    fn clone(&self) -> Self {
        Self {
            session_store: self.session_store.clone(),
            session_service: self.session_service.clone(),
        }
    }
}
