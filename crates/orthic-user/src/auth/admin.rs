//! Administrative authentication operations.
//!
//! Provides administrative functions for managing user authentication:
//! - Session revocation (single or all)
//! - Emergency user disable/enable
//! - User unlock
//!
//! All operations are audit-logged for security compliance.

use std::sync::Arc;

use chrono::Utc;
use orthic_telemetry::warn_;

use crate::auth::audit::{AuditContext, AuditService};
use crate::error::{AuthError, UserError};
use crate::store::{SessionStore, UserStore};
use crate::types::UserStatus;

/// Administrative authentication service.
///
/// Provides privileged operations for managing user authentication.
/// All operations are audit-logged.
///
/// Uses trait objects for flexibility and to avoid generic parameters.
pub struct AdminService {
    user_store: Arc<dyn UserStore>,
    session_store: Arc<dyn SessionStore>,
    audit_service: Option<Arc<AuditService>>,
}

impl AdminService {
    /// Create a new admin service.
    pub fn new(user_store: Arc<dyn UserStore>, session_store: Arc<dyn SessionStore>) -> Self {
        Self {
            user_store,
            session_store,
            audit_service: None,
        }
    }

    /// Create a new admin service with audit logging.
    pub fn with_audit(
        user_store: Arc<dyn UserStore>,
        session_store: Arc<dyn SessionStore>,
        audit_service: Arc<AuditService>,
    ) -> Self {
        Self {
            user_store,
            session_store,
            audit_service: Some(audit_service),
        }
    }

    // =========================================================================
    // Session Management
    // =========================================================================

    /// Revoke a specific user session.
    ///
    /// # Arguments
    /// * `session_id` - Session ID to revoke
    /// * `revoked_by` - Admin user ID performing the revocation
    /// * `ctx` - Audit context (IP, user agent)
    pub async fn revoke_session(
        &self,
        session_id: &str,
        revoked_by: &str,
        ctx: &AuditContext,
    ) -> Result<(), AuthError> {
        // Get session to find user ID
        let session = self
            .session_store
            .get_by_id(session_id)
            .await?
            .ok_or_else(|| AuthError::SessionNotFound(session_id.to_string()))?;

        // Revoke the session
        self.session_store.revoke(session_id).await?;

        // Log the revocation
        if let Some(ref audit) = self.audit_service {
            if let Err(e) = audit
                .log_session_revoked(&session.user_id, ctx, session_id, Some(revoked_by))
                .await
            {
                warn_!(error = %e, "Failed to log session revocation");
            }
        }

        Ok(())
    }

    /// Revoke all sessions for a user.
    ///
    /// # Arguments
    /// * `user_id` - User whose sessions to revoke
    /// * `revoked_by` - Admin user ID performing the revocation
    /// * `ctx` - Audit context (IP, user agent)
    ///
    /// # Returns
    /// Number of sessions revoked
    pub async fn revoke_all_user_sessions(
        &self,
        user_id: &str,
        revoked_by: &str,
        ctx: &AuditContext,
    ) -> Result<i64, AuthError> {
        let count = self.session_store.revoke_all_for_user(user_id).await?;

        // Log the bulk revocation
        if let Some(ref audit) = self.audit_service {
            if let Err(e) = audit
                .log_session_revoked(user_id, ctx, "*", Some(revoked_by))
                .await
            {
                warn_!(error = %e, "Failed to log bulk session revocation");
            }
        }

        Ok(count)
    }

    // =========================================================================
    // User Status Management
    // =========================================================================

    /// Emergency disable a user account.
    ///
    /// Immediately suspends the user and revokes all sessions.
    /// Use for security incidents or policy violations.
    ///
    /// # Arguments
    /// * `user_id` - User to disable
    /// * `reason` - Reason for disabling
    /// * `disabled_by` - Admin user ID performing the action
    /// * `ctx` - Audit context (IP, user agent)
    pub async fn emergency_disable_user(
        &self,
        user_id: &str,
        reason: &str,
        disabled_by: &str,
        ctx: &AuditContext,
    ) -> Result<(), AuthError> {
        // Update user status to Suspended
        self.user_store
            .update_status(user_id, UserStatus::Suspended)
            .await
            .map_err(|e| match e {
                UserError::NotFound(_) => AuthError::UserNotFound(user_id.to_string()),
                _ => AuthError::Internal(e.to_string()),
            })?;

        // Revoke all sessions
        let sessions_revoked = self.session_store.revoke_all_for_user(user_id).await?;

        // Log the emergency disable
        if let Some(ref audit) = self.audit_service {
            let audit_reason = format!(
                "emergency_disable: {} (sessions revoked: {})",
                reason, sessions_revoked
            );
            if let Err(e) = audit
                .log_user_locked(user_id, ctx, &audit_reason, Some(disabled_by))
                .await
            {
                warn_!(error = %e, "Failed to log emergency disable");
            }
        }

        Ok(())
    }

    /// Re-enable a previously disabled user account.
    ///
    /// # Arguments
    /// * `user_id` - User to enable
    /// * `enabled_by` - Admin user ID performing the action
    /// * `ctx` - Audit context (IP, user agent)
    pub async fn enable_user(
        &self,
        user_id: &str,
        enabled_by: &str,
        ctx: &AuditContext,
    ) -> Result<(), AuthError> {
        // Update user status to Active
        self.user_store
            .update_status(user_id, UserStatus::Active)
            .await
            .map_err(|e| match e {
                UserError::NotFound(_) => AuthError::UserNotFound(user_id.to_string()),
                _ => AuthError::Internal(e.to_string()),
            })?;

        // Log the enable
        if let Some(ref audit) = self.audit_service {
            if let Err(e) = audit
                .log_user_unlocked(user_id, ctx, Some(enabled_by))
                .await
            {
                warn_!(error = %e, "Failed to log user enable");
            }
        }

        Ok(())
    }

    /// Unlock a locked user account.
    ///
    /// Clears the locked_until timestamp and resets failed login count.
    ///
    /// # Arguments
    /// * `user_id` - User to unlock
    /// * `unlocked_by` - Admin user ID performing the action
    /// * `ctx` - Audit context (IP, user agent)
    pub async fn unlock_user(
        &self,
        user_id: &str,
        unlocked_by: &str,
        ctx: &AuditContext,
    ) -> Result<(), AuthError> {
        // Unlock the user
        self.user_store.unlock(user_id).await.map_err(|e| match e {
            UserError::NotFound(_) => AuthError::UserNotFound(user_id.to_string()),
            _ => AuthError::Internal(e.to_string()),
        })?;

        // Log the unlock
        if let Some(ref audit) = self.audit_service {
            if let Err(e) = audit
                .log_user_unlocked(user_id, ctx, Some(unlocked_by))
                .await
            {
                warn_!(error = %e, "Failed to log user unlock");
            }
        }

        Ok(())
    }

    /// Lock a user account until a specific time.
    ///
    /// # Arguments
    /// * `user_id` - User to lock
    /// * `until` - Lock expiration time
    /// * `reason` - Reason for locking
    /// * `locked_by` - Admin user ID performing the action
    /// * `ctx` - Audit context (IP, user agent)
    pub async fn lock_user_until(
        &self,
        user_id: &str,
        until: chrono::DateTime<Utc>,
        reason: &str,
        locked_by: &str,
        ctx: &AuditContext,
    ) -> Result<(), AuthError> {
        // Lock the user
        self.user_store
            .lock_until(user_id, until)
            .await
            .map_err(|e| match e {
                UserError::NotFound(_) => AuthError::UserNotFound(user_id.to_string()),
                _ => AuthError::Internal(e.to_string()),
            })?;

        // Log the lock
        if let Some(ref audit) = self.audit_service {
            let lock_reason = format!("{} (until: {})", reason, until);
            if let Err(e) = audit
                .log_user_locked(user_id, ctx, &lock_reason, Some(locked_by))
                .await
            {
                warn_!(error = %e, "Failed to log user lock");
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    // Unit tests would go here with mock stores
    // Integration tests are in tests/test_audit_service.rs
}
