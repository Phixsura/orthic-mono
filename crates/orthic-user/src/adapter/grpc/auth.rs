//! gRPC authentication utilities.
//!
//! Provides JWT authentication for gRPC requests via metadata.

#![allow(clippy::result_large_err)]

use std::sync::Arc;
use tonic::{Request, Status};

use crate::auth::{Claims, JwtService};

/// Metadata key for authorization header.
pub const AUTHORIZATION_KEY: &str = "authorization";

/// Extract and verify JWT token from gRPC request metadata.
///
/// Expects the token in the `authorization` metadata key with format: `Bearer <token>`
///
/// # Example
///
/// ```ignore
/// async fn get_profile(&self, request: Request<GetProfileRequest>) -> Result<Response<...>, Status> {
///     let claims = authenticate(&self.state.jwt_service, &request)?;
///     // Use claims.sub as the authenticated user ID
/// }
/// ```
pub fn authenticate<T>(jwt_service: &Arc<JwtService>, request: &Request<T>) -> Result<Claims, Status> {
    let metadata = request.metadata();

    let auth_value = metadata
        .get(AUTHORIZATION_KEY)
        .ok_or_else(|| Status::unauthenticated("Missing authorization metadata"))?
        .to_str()
        .map_err(|_| Status::unauthenticated("Invalid authorization header encoding"))?;

    let token = auth_value
        .strip_prefix("Bearer ")
        .ok_or_else(|| Status::unauthenticated("Invalid authorization format. Expected: Bearer <token>"))?;

    jwt_service
        .verify_access_token(token)
        .map_err(|e| match e {
            crate::error::AuthError::TokenExpired => Status::unauthenticated("Token expired"),
            crate::error::AuthError::TokenInvalid(msg) => {
                Status::unauthenticated(format!("Invalid token: {}", msg))
            }
            _ => Status::unauthenticated("Authentication failed"),
        })
}

/// Verify that the authenticated user matches the requested user ID.
///
/// For self-service operations (profile, sessions, MFA), the authenticated user
/// can only operate on their own resources.
pub fn verify_self_access(claims: &Claims, requested_user_id: &str) -> Result<(), Status> {
    if claims.sub != requested_user_id {
        return Err(Status::permission_denied(
            "Cannot access resources belonging to another user",
        ));
    }
    Ok(())
}

/// Authenticate and verify self-access in one call.
///
/// Convenience function for self-service endpoints.
pub fn authenticate_self<T>(
    jwt_service: &Arc<JwtService>,
    request: &Request<T>,
    requested_user_id: &str,
) -> Result<Claims, Status> {
    let claims = authenticate(jwt_service, request)?;
    verify_self_access(&claims, requested_user_id)?;
    Ok(claims)
}
