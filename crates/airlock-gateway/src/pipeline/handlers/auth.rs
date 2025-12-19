//! Authentication handler.

use crate::auth::ApiKeyAuth;
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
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

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), OrthicError> {
        let api_key = ctx
            .api_key
            .as_ref()
            .ok_or_else(|| OrthicError::unauthorized("API key not provided"))?;

        // Get endpoint_id from request model field
        let endpoint_id = ctx
            .request
            .as_ref()
            .map(|r| r.model.as_str())
            .ok_or_else(|| OrthicError::internal("request not set in context"))?;

        debug_!(
            request_id = %ctx.request_id,
            endpoint_id = %endpoint_id,
            "authenticating request"
        );

        // Auth already returns OrthicError, just propagate it
        let auth_ctx = self.auth.authenticate(api_key, endpoint_id).await?;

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
