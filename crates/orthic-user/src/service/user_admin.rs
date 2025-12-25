//! User admin service.
//!
//! Handles admin user management: CRUD operations.

use std::str::FromStr;
use std::sync::Arc;

use crate::auth::PasswordHasher;
use crate::dto::{
    CreateUserDto, DeleteUserDto, GetUserDto, ListUsersDto, ListUsersResultDto, UpdateUserDto,
    UserInfoDto,
};
use crate::error::UserError;
use crate::store::{ListUsersOptions, UserStore};
use crate::types::{CreateUser, UpdateUser, UserStatus};

/// User admin service for administrative operations.
pub struct UserAdminService<U: UserStore> {
    user_store: Arc<U>,
    hasher: PasswordHasher,
}

impl<U: UserStore> UserAdminService<U> {
    /// Create a new user admin service.
    pub fn new(user_store: Arc<U>) -> Self {
        Self {
            user_store,
            hasher: PasswordHasher::default(),
        }
    }

    /// Get a user by ID.
    pub async fn get_user(&self, req: GetUserDto) -> Result<UserInfoDto, UserError> {
        let user = self
            .user_store
            .get_by_id(&req.user_id)
            .await?
            .ok_or_else(|| UserError::NotFound(req.user_id.clone()))?;

        Ok(UserInfoDto::from(user))
    }

    /// List users with pagination and filtering.
    pub async fn list_users(&self, req: ListUsersDto) -> Result<ListUsersResultDto, UserError> {
        let page = req.page.max(1);
        let page_size = req.page_size.clamp(1, 100);

        let status = req
            .status
            .as_ref()
            .and_then(|s| UserStatus::from_str(s).ok());

        let options = ListUsersOptions {
            organization_id: req.organization_id.clone(),
            status,
            search: req.search.clone(),
            limit: page_size,
            offset: (page - 1) * page_size,
        };

        let users = self.user_store.list(options.clone()).await?;

        let total = self
            .user_store
            .count(ListUsersOptions {
                organization_id: req.organization_id,
                status,
                search: req.search,
                limit: u32::MAX,
                offset: 0,
            })
            .await?;

        let user_infos: Vec<UserInfoDto> = users.iter().map(UserInfoDto::from).collect();

        Ok(ListUsersResultDto {
            users: user_infos,
            total,
            page,
            page_size,
        })
    }

    /// Create a new user.
    pub async fn create_user(&self, req: CreateUserDto) -> Result<UserInfoDto, UserError> {
        // Hash password
        let password_hash = self
            .hasher
            .hash(&req.password)
            .map_err(|e| UserError::Internal(e.to_string()))?;

        // Create user
        let create = CreateUser {
            email: req.email,
            display_name: req.display_name,
            password_hash: Some(password_hash),
            locale: req.locale,
            phone: None,
        };

        let user = self.user_store.create(create).await?;

        Ok(UserInfoDto::from(user))
    }

    /// Update a user.
    pub async fn update_user(&self, req: UpdateUserDto) -> Result<UserInfoDto, UserError> {
        // Update profile fields
        let update = UpdateUser {
            display_name: req.display_name,
            avatar_url: req.avatar_url,
            locale: req.locale,
            phone: None,
        };

        let mut user = self.user_store.update(&req.user_id, update).await?;

        // Update status if provided
        if let Some(ref status_str) = req.status {
            if let Ok(status) = UserStatus::from_str(status_str) {
                self.user_store
                    .update_status(&req.user_id, status)
                    .await?;

                // Re-fetch user to get updated status
                user = self
                    .user_store
                    .get_by_id(&req.user_id)
                    .await?
                    .ok_or_else(|| UserError::NotFound(req.user_id.clone()))?;
            }
        }

        Ok(UserInfoDto::from(user))
    }

    /// Delete a user (soft delete).
    pub async fn delete_user(&self, req: DeleteUserDto) -> Result<(), UserError> {
        self.user_store.delete(&req.user_id).await
    }
}

impl<U: UserStore + Clone> Clone for UserAdminService<U> {
    fn clone(&self) -> Self {
        Self {
            user_store: self.user_store.clone(),
            hasher: PasswordHasher::default(),
        }
    }
}
