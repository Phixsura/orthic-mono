//! Feedback API for Gateway.
//!
//! Provides `/v1/feedback` endpoint for enterprise customers to submit
//! user feedback using API Key authentication.
//!
//! This enables B2B2C scenarios where:
//! - Enterprise (B) uses their API Key to submit feedback
//! - End user (C) provides `end_user_id` for tracking

use orthic_core::server::BoxBody;
use http::{Request, Response, StatusCode};
use http_body_util::BodyExt;
use orthic_common::LogId;
use orthic_storage::{
    hash_key, ActorType, ChatLogStore, FeedbackStore, GatewayCache, RequestFeedbackChangeset, StorageError,
};
use orthic_telemetry::{info_, warn_};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Request body for submitting feedback via Gateway API.
#[derive(Debug, Clone, Deserialize)]
pub struct SubmitFeedbackRequest {
    /// The logid (request_id) of the original request.
    pub request_id: String,
    /// Feedback rating: 1 = positive (thumbs up), -1 = negative (thumbs down).
    pub rating: i16,
    /// Optional comment from the end user.
    #[serde(default)]
    pub comment: Option<String>,
    /// Optional tags like "accurate", "helpful", "incorrect".
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Enterprise customer's end user ID (for B2B2C tracking).
    #[serde(default)]
    pub end_user_id: Option<String>,
}

/// Response body for feedback submission.
#[derive(Debug, Clone, Serialize)]
pub struct FeedbackResponse {
    pub success: bool,
    pub request_id: String,
    pub rating: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Error response for feedback API.
#[derive(Debug, Clone, Serialize)]
pub struct FeedbackError {
    pub error: String,
    pub code: String,
}

/// Feedback handler for Gateway.
pub struct FeedbackHandler {
    gateway_cache: Arc<GatewayCache>,
    feedback_store: FeedbackStore,
    chat_log_store: ChatLogStore,
}

impl FeedbackHandler {
    /// Create a new feedback handler.
    pub fn new(gateway_cache: Arc<GatewayCache>, pool: orthic_storage::DbPool) -> Self {
        Self {
            gateway_cache,
            feedback_store: FeedbackStore::new(pool.clone()),
            chat_log_store: ChatLogStore::new(pool),
        }
    }

    /// Handle POST /v1/feedback request.
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
        logid: &LogId,
    ) -> Response<BoxBody> {
        // Extract API Key from Authorization header
        let api_key = match Self::extract_api_key(&req) {
            Some(key) => key,
            None => {
                return Self::error_response(
                    StatusCode::UNAUTHORIZED,
                    "missing_api_key",
                    "Authorization header with Bearer token is required",
                );
            }
        };

        // Validate API Key using hash lookup
        let key_hash = hash_key(&api_key);
        let api_key_record = match self.gateway_cache.get_api_key_by_hash(&key_hash).await {
            Ok(record) => record,
            Err(e) => {
                warn_!(logid = %logid, error = %e, "API key validation failed");
                return Self::error_response(
                    StatusCode::UNAUTHORIZED,
                    "invalid_api_key",
                    "Invalid or expired API key",
                );
            }
        };

        // Check if API key is enabled
        if !api_key_record.enabled {
            return Self::error_response(
                StatusCode::UNAUTHORIZED,
                "api_key_disabled",
                "API key is disabled",
            );
        }

        // Build auth context from API key record
        let auth_context = FeedbackAuthContext {
            api_key_id: api_key_record.id,
            workspace_id: api_key_record.workspace_id,
            organization_id: Some(api_key_record.organization_id),
        };

        // Parse request body
        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                warn_!(logid = %logid, error = %e, "failed to read request body");
                return Self::error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_body",
                    "Failed to read request body",
                );
            }
        };

        let feedback_req: SubmitFeedbackRequest = match serde_json::from_slice(&body) {
            Ok(r) => r,
            Err(e) => {
                warn_!(logid = %logid, error = %e, "invalid request body");
                return Self::error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_json",
                    &format!("Invalid JSON: {}", e),
                );
            }
        };

        // Validate rating
        if feedback_req.rating != 1 && feedback_req.rating != -1 {
            return Self::error_response(
                StatusCode::BAD_REQUEST,
                "invalid_rating",
                "Rating must be 1 (positive) or -1 (negative)",
            );
        }

        // Verify the request exists and belongs to this workspace
        let chat_log = match self
            .chat_log_store
            .get_by_logid_for_workspace(&feedback_req.request_id, &auth_context.workspace_id)
            .await
        {
            Ok(log) => log,
            Err(StorageError::NotFound(_)) => {
                return Self::error_response(
                    StatusCode::NOT_FOUND,
                    "request_not_found",
                    "Request not found or does not belong to this workspace",
                );
            }
            Err(e) => {
                warn_!(logid = %logid, error = %e, "failed to lookup chat log");
                return Self::error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Failed to verify request",
                );
            }
        };

        // Build changeset with audit info
        let changeset = RequestFeedbackChangeset::new()
            .logid(&feedback_req.request_id)
            .workspace_id(&auth_context.workspace_id)
            .organization_id(auth_context.organization_id.clone())
            .api_key_id(Some(auth_context.api_key_id.clone()))
            .rating(feedback_req.rating)
            .comment(feedback_req.comment)
            .tags(feedback_req.tags)
            .model(chat_log.model)
            .route_id(chat_log.route_id)
            .provider_id(chat_log.provider_id)
            .feedback_source(Some("gateway_api".to_string()))
            .end_user_id(feedback_req.end_user_id)
            .created_by(&auth_context.api_key_id, ActorType::ApiKey);

        // Submit feedback
        match self.feedback_store.submit(changeset).await {
            Ok(_id) => {
                info_!(
                    logid = %logid,
                    request_id = %feedback_req.request_id,
                    rating = feedback_req.rating,
                    workspace_id = %auth_context.workspace_id,
                    "feedback submitted via gateway API"
                );
                Self::success_response(&feedback_req.request_id, feedback_req.rating)
            }
            Err(e) => {
                warn_!(logid = %logid, error = %e, "failed to submit feedback");
                Self::error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Failed to submit feedback",
                )
            }
        }
    }

    /// Extract API key from Authorization header.
    fn extract_api_key<B>(req: &Request<B>) -> Option<String> {
        req.headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_string())
    }

    /// Create success response.
    ///
    /// QUAL (QUAL-H003 fix): Handle serialization and response building errors gracefully
    fn success_response(request_id: &str, rating: i16) -> Response<BoxBody> {
        let response = FeedbackResponse {
            success: true,
            request_id: request_id.to_string(),
            rating,
            message: None,
        };

        Self::build_json_response(StatusCode::OK, &response)
    }

    /// Create error response.
    ///
    /// QUAL (QUAL-H003 fix): Handle serialization and response building errors gracefully
    fn error_response(status: StatusCode, code: &str, message: &str) -> Response<BoxBody> {
        let response = FeedbackError {
            error: message.to_string(),
            code: code.to_string(),
        };

        Self::build_json_response(status, &response)
    }

    /// Build a JSON response, handling serialization and builder errors gracefully.
    ///
    /// QUAL (QUAL-H003 fix): Returns a fallback plain text error response if JSON
    /// serialization or response building fails, instead of panicking.
    fn build_json_response<T: serde::Serialize>(status: StatusCode, body: &T) -> Response<BoxBody> {
        match serde_json::to_vec(body) {
            Ok(json_body) => {
                Response::builder()
                    .status(status)
                    .header("Content-Type", "application/json")
                    .body(BoxBody::new(http_body_util::Full::new(json_body.into())))
                    .unwrap_or_else(|_| Self::fallback_error_response())
            }
            Err(e) => {
                // Log serialization error and return a fallback response
                orthic_telemetry::error_!(
                    error = %e,
                    "failed to serialize feedback response"
                );
                Self::fallback_error_response()
            }
        }
    }

    /// Fallback error response when JSON serialization fails.
    fn fallback_error_response() -> Response<BoxBody> {
        Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .header("Content-Type", "text/plain")
            .body(BoxBody::new(http_body_util::Full::new(
                "Internal server error".into(),
            )))
            .expect("static fallback response should never fail")
    }
}

/// Context returned from API key validation for feedback.
#[derive(Debug, Clone)]
pub struct FeedbackAuthContext {
    pub api_key_id: String,
    pub workspace_id: String,
    pub organization_id: Option<String>,
}
