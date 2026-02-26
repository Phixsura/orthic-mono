//! Transform handlers for request/response modification.
//!
//! Provides handlers for transforming requests and responses based on RouteConfig:
//! - `RequestTransformHandler` - Modifies request parameters (PRE_FORWARD phase)
//! - `ResponseTransformHandler` - Modifies response data (POST_RESPONSE phase)

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{RequestTransform, ResponseTransform, TransformConfig};
use async_trait::async_trait;
use orthic_telemetry::{debug_, info_, metrics};
use std::collections::HashMap;

/// Handler for request transformation.
///
/// Applies transformations to outgoing requests:
/// - Parameter overrides (temperature, max_tokens, etc.)
/// - Parameter constraints (min/max limits)
/// - Message limits
pub struct RequestTransformHandler;

impl RequestTransformHandler {
    /// Create a new request transform handler.
    pub fn new() -> Self {
        Self
    }

    /// Get transform config from route auth context.
    fn get_transform_config(ctx: &PipelineContext) -> Option<TransformConfig> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.transform.clone())
    }

    /// Apply request transformations and store in extensions.
    fn apply_request_transform(
        ctx: &PipelineContext,
        transform: &RequestTransform,
    ) -> Result<(), OrthicError> {
        let mut applied_transforms: Vec<String> = Vec::new();

        // Get org_id, workspace_id and route_id for metrics
        let (org_id, workspace_id, route_id) = ctx
            .auth()
            .map(|a| {
                (
                    a.api_key.organization_id.clone(),
                    a.api_key.workspace_id.clone(),
                    a.route.id.clone(),
                )
            })
            .unwrap_or_default();

        // Store parameter overrides in extensions
        if let Some(ref params) = transform.params {
            let mut overrides: HashMap<String, serde_json::Value> = HashMap::new();

            if let Some(temp) = params.temperature {
                overrides.insert("temperature".to_string(), serde_json::json!(temp));
            }
            if let Some(max_tokens) = params.max_tokens {
                overrides.insert("max_tokens".to_string(), serde_json::json!(max_tokens));
            }
            if let Some(top_p) = params.top_p {
                overrides.insert("top_p".to_string(), serde_json::json!(top_p));
            }
            if let Some(presence) = params.presence_penalty {
                overrides.insert("presence_penalty".to_string(), serde_json::json!(presence));
            }
            if let Some(frequency) = params.frequency_penalty {
                overrides.insert(
                    "frequency_penalty".to_string(),
                    serde_json::json!(frequency),
                );
            }

            if !overrides.is_empty() {
                ctx.insert("params_override", overrides.clone());
                applied_transforms.push(format!("params_override: {} fields", overrides.len()));
                // Record transform metric for params override
                metrics::record_transform_operation(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "request",
                    "param_override",
                );
            }
        }

        // Store constraints in extensions
        if let Some(ref constraints) = transform.constraints {
            if let Some(ref max_tokens) = constraints.max_tokens {
                if let Some(max) = max_tokens.max {
                    ctx.insert("max_tokens_limit", max as u32);
                    applied_transforms.push(format!("max_tokens_limit: {}", max));
                    // Record transform metric for max_tokens constraint
                    metrics::record_transform_operation(
                        &org_id,
                        &workspace_id,
                        &route_id,
                        "request",
                        "param_constrain",
                    );
                }
            }
        }

        // Store message limits from messages config
        if let Some(ref messages) = transform.messages {
            if let Some(limit) = messages.max_messages {
                ctx.insert("message_limit", limit as usize);
                applied_transforms.push(format!("message_limit: {}", limit));
                // Record transform metric for message limit
                metrics::record_transform_operation(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "request",
                    "message_truncate",
                );
            }
            if let Some(limit) = messages.max_content_length {
                ctx.insert("max_content_length", limit as usize);
                applied_transforms.push(format!("max_content_length: {}", limit));
                // Record transform metric for content length limit
                metrics::record_transform_operation(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "request",
                    "message_truncate",
                );
            }
        }

        if !applied_transforms.is_empty() {
            info_!(
                logid = %ctx.logid,
                transforms = ?applied_transforms,
                "applied request transforms"
            );
        }

        Ok(())
    }
}

impl Default for RequestTransformHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for RequestTransformHandler {
    fn name(&self) -> &'static str {
        "request_transform"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get transform config from route
        let transform_config = match Self::get_transform_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no transform config, skipping"
                );
                return Ok(());
            }
        };

        // Check if request transform is configured
        let request_transform = match transform_config.request {
            Some(ref t) => t,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no request transform configured, skipping"
                );
                return Ok(());
            }
        };

        Self::apply_request_transform(ctx, request_transform)
    }
}

/// Handler for response transformation.
///
/// Applies transformations to incoming responses:
/// - Format normalization
/// - Field filtering (include/exclude)
pub struct ResponseTransformHandler;

impl ResponseTransformHandler {
    /// Create a new response transform handler.
    pub fn new() -> Self {
        Self
    }

    /// Get transform config from route auth context.
    fn get_transform_config(ctx: &PipelineContext) -> Option<TransformConfig> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.transform.clone())
    }

    /// Apply response transformations.
    fn apply_response_transform(
        ctx: &PipelineContext,
        transform: &ResponseTransform,
    ) -> Result<(), OrthicError> {
        let mut applied_transforms: Vec<String> = Vec::new();

        // Get org_id, workspace_id and route_id for metrics
        let (org_id, workspace_id, route_id) = ctx
            .auth()
            .map(|a| {
                (
                    a.api_key.organization_id.clone(),
                    a.api_key.workspace_id.clone(),
                    a.route.id.clone(),
                )
            })
            .unwrap_or_default();

        // Store normalize flag
        if transform.normalize.unwrap_or(false) {
            ctx.insert("normalize_response", true);
            applied_transforms.push("normalize".to_string());
            // Record transform metric for normalize
            metrics::record_transform_operation(
                &org_id,
                &workspace_id,
                &route_id,
                "response",
                "normalize",
            );
        }

        // Store fields to exclude
        if let Some(ref fields) = transform.exclude_fields {
            if !fields.is_empty() {
                ctx.insert("strip_response_fields", fields.clone());
                applied_transforms.push(format!("exclude_fields: {:?}", fields));
                // Record transform metric for exclude_fields
                metrics::record_transform_operation(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "response",
                    "field_filter",
                );
            }
        }

        // Store fields to include (whitelist)
        if let Some(ref fields) = transform.include_fields {
            if !fields.is_empty() {
                ctx.insert("include_response_fields", fields.clone());
                applied_transforms.push(format!("include_fields: {:?}", fields));
                // Record transform metric for include_fields
                metrics::record_transform_operation(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "response",
                    "field_filter",
                );
            }
        }

        // Store JSONata expression if present
        if let Some(ref jsonata) = transform.jsonata {
            ctx.insert("jsonata_transform", jsonata.clone());
            applied_transforms.push("jsonata".to_string());
            // Record transform metric for jsonata
            metrics::record_transform_operation(
                &org_id,
                &workspace_id,
                &route_id,
                "response",
                "jsonata",
            );
        }

        // Handle disclaimer injection
        if let Some(ref disclaimer) = transform.disclaimer {
            if disclaimer.enabled.unwrap_or(true) {
                use crate::filter::{should_inject, DisclaimerTemplates};
                use crate::routing::{DisclaimerPosition, DisclaimerType};

                // Check conditions against liability findings from LiabilityHandler
                let has_liability = ctx.get::<Vec<String>>("liability_findings").is_some();
                let liability_types = ctx
                    .get::<Vec<String>>("liability_findings")
                    .unwrap_or_default();

                if should_inject(
                    disclaimer.conditional.as_ref(),
                    has_liability,
                    &liability_types,
                ) {
                    let text = disclaimer
                        .custom_text
                        .as_deref()
                        .unwrap_or_else(|| {
                            DisclaimerTemplates::get(
                                disclaimer
                                    .disclaimer_type
                                    .unwrap_or(DisclaimerType::General),
                            )
                        })
                        .to_string();

                    let position = disclaimer.position.unwrap_or(DisclaimerPosition::Append);

                    // Store disclaimer info in context for the forwarder to apply
                    ctx.insert("disclaimer_text", text);
                    ctx.insert(
                        "disclaimer_position",
                        format!("{:?}", position).to_lowercase(),
                    );

                    applied_transforms
                        .push(format!("disclaimer: {:?}", disclaimer.disclaimer_type));
                    metrics::record_transform_operation(
                        &org_id,
                        &workspace_id,
                        &route_id,
                        "response",
                        "disclaimer",
                    );
                }
            }
        }

        if !applied_transforms.is_empty() {
            info_!(
                logid = %ctx.logid,
                transforms = ?applied_transforms,
                "applied response transforms"
            );
        }

        Ok(())
    }
}

impl Default for ResponseTransformHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for ResponseTransformHandler {
    fn name(&self) -> &'static str {
        "response_transform"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get transform config from route
        let transform_config = match Self::get_transform_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no transform config, skipping"
                );
                return Ok(());
            }
        };

        // Check if response transform is configured
        let response_transform = match transform_config.response {
            Some(ref t) => t,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no response transform configured, skipping"
                );
                return Ok(());
            }
        };

        Self::apply_response_transform(ctx, response_transform)
    }
}

/// Apply stored request transforms to a JSON request body.
///
/// This utility function is used by the forwarder to apply transforms
/// that were stored by the RequestTransformHandler.
pub fn apply_stored_request_transforms(
    ctx: &PipelineContext,
    body: &mut serde_json::Value,
) -> bool {
    let mut modified = false;

    // Apply parameter overrides
    if let Some(overrides) = ctx.get::<HashMap<String, serde_json::Value>>("params_override") {
        if let Some(obj) = body.as_object_mut() {
            for (key, value) in overrides {
                obj.insert(key, value);
                modified = true;
            }
        }
    }

    // Apply max_tokens limit
    if let Some(limit) = ctx.get::<u32>("max_tokens_limit") {
        if let Some(obj) = body.as_object_mut() {
            // Only override if not set or exceeds limit
            let current = obj.get("max_tokens").and_then(|v| v.as_u64());
            if current.is_none() || current.unwrap() > limit as u64 {
                obj.insert("max_tokens".to_string(), serde_json::json!(limit));
                modified = true;
            }
        }
    }

    modified
}

/// Apply stored response transforms to a JSON response body.
///
/// This utility function is used by the forwarder to apply transforms
/// that were stored by the ResponseTransformHandler.
pub fn apply_stored_response_transforms(
    ctx: &PipelineContext,
    body: &mut serde_json::Value,
) -> bool {
    let mut modified = false;

    // Strip excluded fields
    if let Some(fields) = ctx.get::<Vec<String>>("strip_response_fields") {
        if let Some(obj) = body.as_object_mut() {
            for field in fields {
                if obj.remove(&field).is_some() {
                    modified = true;
                }
            }
        }
    }

    // Keep only included fields (whitelist)
    if let Some(fields) = ctx.get::<Vec<String>>("include_response_fields") {
        if let Some(obj) = body.as_object_mut() {
            let keys_to_remove: Vec<String> = obj
                .keys()
                .filter(|k| !fields.contains(k))
                .cloned()
                .collect();
            for key in keys_to_remove {
                obj.remove(&key);
                modified = true;
            }
        }
    }

    // Apply disclaimer injection to message content in choices
    if let Some(text) = ctx.get::<String>("disclaimer_text") {
        let position = ctx
            .get::<String>("disclaimer_position")
            .unwrap_or_else(|| "append".to_string());
        if let Some(obj) = body.as_object_mut() {
            if let Some(choices) = obj.get_mut("choices") {
                if let Some(choices_arr) = choices.as_array_mut() {
                    for choice in choices_arr.iter_mut() {
                        if let Some(message) = choice.get_mut("message") {
                            if let Some(content) = message.get_mut("content") {
                                if let Some(content_str) = content.as_str() {
                                    let new_content = if position == "prepend" {
                                        format!("{}\n\n{}", text, content_str)
                                    } else {
                                        format!("{}{}", content_str, text)
                                    };
                                    *content = serde_json::json!(new_content);
                                    modified = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    modified
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_apply_request_transforms_override() {
        let ctx = PipelineContext::new("test-123");
        let mut overrides = HashMap::new();
        overrides.insert("temperature".to_string(), serde_json::json!(0.7));
        ctx.insert("params_override", overrides);

        let mut body = serde_json::json!({
            "model": "gpt-4",
            "temperature": 1.0
        });

        let modified = apply_stored_request_transforms(&ctx, &mut body);
        assert!(modified);
        assert_eq!(body["temperature"], 0.7);
    }

    #[test]
    fn test_apply_request_transforms_max_tokens() {
        let ctx = PipelineContext::new("test-123");
        ctx.insert("max_tokens_limit", 100u32);

        let mut body = serde_json::json!({
            "model": "gpt-4",
            "max_tokens": 500
        });

        let modified = apply_stored_request_transforms(&ctx, &mut body);
        assert!(modified);
        assert_eq!(body["max_tokens"], 100);
    }

    #[test]
    fn test_apply_response_transforms_strip() {
        let ctx = PipelineContext::new("test-123");
        ctx.insert(
            "strip_response_fields",
            vec!["system_fingerprint".to_string()],
        );

        let mut body = serde_json::json!({
            "id": "chatcmpl-123",
            "system_fingerprint": "fp_abc123"
        });

        let modified = apply_stored_response_transforms(&ctx, &mut body);
        assert!(modified);
        assert!(body.get("system_fingerprint").is_none());
    }

    #[test]
    fn test_apply_response_transforms_disclaimer_append() {
        let ctx = PipelineContext::new("test-123");
        ctx.insert(
            "disclaimer_text",
            "\n\n---\nDisclaimer: AI generated.".to_string(),
        );
        ctx.insert("disclaimer_position", "append".to_string());

        let mut body = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "Here is my response."
                }
            }]
        });

        let modified = apply_stored_response_transforms(&ctx, &mut body);
        assert!(modified);
        let content = body["choices"][0]["message"]["content"].as_str().unwrap();
        assert!(content.starts_with("Here is my response."));
        assert!(content.contains("Disclaimer: AI generated."));
    }

    #[test]
    fn test_apply_response_transforms_disclaimer_prepend() {
        let ctx = PipelineContext::new("test-123");
        ctx.insert("disclaimer_text", "Disclaimer: AI content.".to_string());
        ctx.insert("disclaimer_position", "prepend".to_string());

        let mut body = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "Here is my response."
                }
            }]
        });

        let modified = apply_stored_response_transforms(&ctx, &mut body);
        assert!(modified);
        let content = body["choices"][0]["message"]["content"].as_str().unwrap();
        assert!(content.starts_with("Disclaimer: AI content."));
        assert!(content.ends_with("Here is my response."));
    }

    #[test]
    fn test_apply_response_transforms_disclaimer_no_choices() {
        let ctx = PipelineContext::new("test-123");
        ctx.insert("disclaimer_text", "Disclaimer text.".to_string());
        ctx.insert("disclaimer_position", "append".to_string());

        let mut body = serde_json::json!({
            "id": "chatcmpl-123",
            "model": "gpt-4"
        });

        // No choices field - should not modify
        let modified = apply_stored_response_transforms(&ctx, &mut body);
        assert!(!modified);
    }

    #[test]
    fn test_apply_response_transforms_include() {
        let ctx = PipelineContext::new("test-123");
        ctx.insert(
            "include_response_fields",
            vec!["id".to_string(), "choices".to_string()],
        );

        let mut body = serde_json::json!({
            "id": "chatcmpl-123",
            "choices": [],
            "system_fingerprint": "fp_abc123",
            "model": "gpt-4"
        });

        let modified = apply_stored_response_transforms(&ctx, &mut body);
        assert!(modified);
        assert!(body.get("id").is_some());
        assert!(body.get("choices").is_some());
        assert!(body.get("system_fingerprint").is_none());
        assert!(body.get("model").is_none());
    }
}
