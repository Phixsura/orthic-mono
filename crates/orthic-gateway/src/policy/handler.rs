//! Policy engine pipeline handler.
//!
//! Evaluates policy rules from RouteConfig against the current request context.

use super::evaluator::{PolicyContext, PolicyEvaluator};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_common::ErrorCode;
use orthic_route_protocol::{PolicyAction, PolicyConfig};
use orthic_telemetry::{debug_, info_, warn_};

/// Pipeline handler that evaluates policy rules.
#[derive(Default)]
pub struct PolicyHandler;

impl PolicyHandler {
    pub fn new() -> Self {
        Self
    }

    fn get_policy_config(ctx: &PipelineContext) -> Option<PolicyConfig> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.policy.clone())
    }

    /// Build a PolicyContext from the PipelineContext.
    fn build_policy_context(ctx: &PipelineContext) -> PolicyContext {
        let auth = ctx.auth();

        let model = auth.as_ref().and_then(|a| {
            a.parsed_config
                .routing
                .as_ref()
                .and_then(|r| r.targets.first().map(|t| t.model.clone()))
        });

        let provider = auth.as_ref().and_then(|a| {
            a.parsed_config
                .routing
                .as_ref()
                .and_then(|r| r.targets.first().map(|t| t.provider_id.clone()))
        });

        let route_id = auth.as_ref().map(|a| a.route.id.clone());

        // Check if PII was detected by input guardrails
        let pii_detected = ctx.get::<bool>("pii_detected").unwrap_or(false);
        let pii_types = ctx.get::<Vec<String>>("pii_types").unwrap_or_default();

        // Check if injection was detected
        let injection_detected = ctx.get::<bool>("injection_detected").unwrap_or(false);

        // Token count from context
        let token_count = Some(ctx.input_tokens());

        // Current hour UTC
        let current_hour_utc = chrono::Utc::now().hour() as u8;

        PolicyContext {
            model,
            provider,
            route_id,
            pii_detected,
            pii_types,
            injection_detected,
            liability_detected: false, // Liability detection happens in post_response
            liability_types: Vec::new(),
            estimated_cost_usd: None,
            budget_usage_percent: None,
            token_count,
            client_ip: ctx.get::<String>("client_ip"),
            headers: ctx
                .get::<Vec<(String, String)>>("request_headers")
                .unwrap_or_default(),
            current_hour_utc,
        }
    }
}

#[async_trait]
impl Handler<PipelineContext> for PolicyHandler {
    fn name(&self) -> &'static str {
        "policy_engine"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let config = match Self::get_policy_config(ctx) {
            Some(c) => c,
            None => return Ok(()),
        };

        let rules = match &config.rules {
            Some(r) if !r.is_empty() => r,
            _ => return Ok(()),
        };

        debug_!(
            logid = %ctx.logid,
            rule_count = rules.len(),
            "evaluating policy rules"
        );

        let policy_ctx = Self::build_policy_context(ctx);
        let decision = match PolicyEvaluator::evaluate(&config, &policy_ctx) {
            Some(d) => d,
            None => {
                debug_!(logid = %ctx.logid, "no policy rule matched");
                return Ok(());
            }
        };

        info_!(
            logid = %ctx.logid,
            rule = %decision.rule_name,
            action_count = decision.actions.len(),
            "policy rule matched"
        );

        ctx.insert("policy_matched_rule", decision.rule_name.clone());

        // Execute actions
        for action in &decision.actions {
            match action {
                PolicyAction::Block { message } => {
                    let msg = message.as_deref().unwrap_or("Blocked by policy");
                    warn_!(
                        logid = %ctx.logid,
                        rule = %decision.rule_name,
                        "policy engine blocking request"
                    );
                    return Err(OrthicError::new(ErrorCode::CONTENT_BLOCKED, msg));
                }
                PolicyAction::FlagForReview => {
                    ctx.insert("policy_flagged", true);
                }
                PolicyAction::InjectDisclaimer { template } => {
                    ctx.insert("policy_disclaimer", template.clone());
                }
                PolicyAction::DowngradeModel { from: _, to } => {
                    ctx.insert("fallback_model", to.clone());
                    info_!(
                        logid = %ctx.logid,
                        to = %to,
                        "policy engine downgrading model"
                    );
                }
                PolicyAction::LogEvent { level, message } => {
                    let msg = message.as_deref().unwrap_or("policy event");
                    match level.as_deref().unwrap_or("info") {
                        "warn" => warn_!(logid = %ctx.logid, rule = %decision.rule_name, "{msg}"),
                        _ => info_!(logid = %ctx.logid, rule = %decision.rule_name, "{msg}"),
                    }
                }
                PolicyAction::SetHeader { key, value } => {
                    let mut headers: Vec<(String, String)> = ctx
                        .get::<Vec<(String, String)>>("policy_response_headers")
                        .unwrap_or_default();
                    headers.push((key.clone(), value.clone()));
                    ctx.insert("policy_response_headers", headers);
                }
                // These actions are recorded in context for downstream handlers
                PolicyAction::RedactPii { types } => {
                    ctx.insert("policy_redact_pii", types.clone().unwrap_or_default());
                }
                PolicyAction::RouteToProvider { provider_id, model } => {
                    ctx.insert("policy_route_provider", provider_id.clone());
                    if let Some(m) = model {
                        ctx.insert("policy_route_model", m.clone());
                    }
                }
                PolicyAction::WebhookNotify { url } => {
                    ctx.insert("policy_webhook_url", url.clone());
                }
                PolicyAction::ThrottleRate { rpm } => {
                    ctx.insert("policy_throttle_rpm", *rpm);
                }
                PolicyAction::RequireApproval => {
                    ctx.insert("policy_require_approval", true);
                }
            }
        }

        Ok(())
    }

    fn required(&self) -> bool {
        false
    }
}

use chrono::Timelike;
