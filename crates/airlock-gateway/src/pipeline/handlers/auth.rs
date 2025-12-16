//! Authentication handler.

use crate::auth::ApiKeyAuth;
use crate::pipeline::dag::{Handler, PipelineContext, StepError};
use async_trait::async_trait;
use orthic_telemetry::debug_;

/// Handler for API key authentication and endpoint resolution.
pub struct AuthHandler {
    auth: ApiKeyAuth,
}

impl AuthHandler {
    pub fn new(auth: ApiKeyAuth) -> Self {
        Self { auth }
    }
}

#[async_trait]
impl Handler<PipelineContext> for AuthHandler {
    fn name(&self) -> &'static str {
        "auth"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        let api_key = ctx
            .api_key
            .as_ref()
            .ok_or_else(|| StepError::unauthorized("auth", "API key not provided"))?;

        // Get endpoint_id from request model field
        let endpoint_id = ctx
            .request
            .as_ref()
            .map(|r| r.model.as_str())
            .ok_or_else(|| StepError::internal("auth", "request not set in context"))?;

        debug_!(
            request_id = %ctx.request_id,
            endpoint_id = %endpoint_id,
            "authenticating request"
        );

        let auth_ctx = self
            .auth
            .authenticate(api_key, endpoint_id)
            .await
            .map_err(|e| match e {
                crate::auth::AuthError::InvalidKey => {
                    StepError::unauthorized("auth", "Invalid or expired API key")
                }
                crate::auth::AuthError::EndpointNotAllowed => {
                    StepError::forbidden("auth", "Endpoint not allowed for this API key")
                }
                crate::auth::AuthError::EndpointNotFound => {
                    StepError::not_found("auth", "Endpoint not found")
                }
                crate::auth::AuthError::ProviderNotFound => {
                    StepError::unavailable("auth", "Provider not available")
                }
                crate::auth::AuthError::Internal(msg) => StepError::internal("auth", msg),
            })?;

        debug_!(
            request_id = %ctx.request_id,
            api_key_id = %auth_ctx.api_key.id,
            endpoint_id = %auth_ctx.endpoint.id,
            provider_id = %auth_ctx.provider.id,
            "authentication successful"
        );

        ctx.set_auth(auth_ctx);

        Ok(())
    }
}
