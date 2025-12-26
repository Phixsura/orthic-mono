//! User profile service.
//!
//! Handles user profile operations: get, update, change password.

use std::sync::Arc;

use crate::auth::PasswordHasher;
use crate::dto::{ChangePasswordDto, GetProfileDto, UpdateProfileDto, UserInfoDto};
use crate::error::AuthError;
use crate::store::UserStore;
use crate::types::UpdateUser;

/// Profile service for user self-service operations.
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct ProfileService {
    user_store: Arc<dyn UserStore>,
    hasher: PasswordHasher,
}

impl ProfileService {
    /// Create a new profile service.
    pub fn new(user_store: Arc<dyn UserStore>) -> Self {
        Self {
            user_store,
            hasher: PasswordHasher::default(),
        }
    }

    /// Get user profile.
    pub async fn get_profile(&self, req: GetProfileDto) -> Result<UserInfoDto, AuthError> {
        let user = self
            .user_store
            .get_by_id(&req.user_id)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .ok_or_else(|| AuthError::UserNotFound(req.user_id.clone()))?;

        Ok(UserInfoDto::from(user))
    }

    /// Update user profile.
    pub async fn update_profile(&self, req: UpdateProfileDto) -> Result<UserInfoDto, AuthError> {
        let update = UpdateUser {
            display_name: req.display_name,
            avatar_url: req.avatar_url,
            locale: req.locale,
            phone: None, // Phone updates require verification flow
        };

        let user = self
            .user_store
            .update(&req.user_id, update)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(UserInfoDto::from(user))
    }

    /// Change user password.
    pub async fn change_password(&self, req: ChangePasswordDto) -> Result<(), AuthError> {
        // Get current password hash
        let password_hash = self
            .user_store
            .get_password_hash(&req.user_id)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .ok_or(AuthError::InvalidCredentials)?;

        // Verify current password
        let valid = self
            .hasher
            .verify(&req.current_password, &password_hash)
            .map_err(|_| AuthError::InvalidCredentials)?;

        if !valid {
            return Err(AuthError::InvalidCredentials);
        }

        // Hash new password
        let new_hash = self
            .hasher
            .hash(&req.new_password)
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        // Update password
        self.user_store
            .update_password(&req.user_id, &new_hash)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(())
    }
}

impl Clone for ProfileService {
    fn clone(&self) -> Self {
        Self {
            user_store: self.user_store.clone(),
            hasher: PasswordHasher::default(),
        }
    }
}
