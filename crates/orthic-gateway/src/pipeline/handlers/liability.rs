//! Liability risk detection handler.
//!
//! Detects content in AI responses that could create legal, financial, or medical liability.

use crate::filter::LiabilityDetector;
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{LiabilityAction, LiabilityConfig};
use async_trait::async_trait;
use orthic_common::ErrorCode;
use orthic_telemetry::{debug_, info_, warn_};

/// Handler that detects liability risks in AI output.
#[derive(Default)]
pub struct LiabilityHandler;

impl LiabilityHandler {
    pub fn new() -> Self {
        Self
    }

    fn get_liability_config(ctx: &PipelineContext) -> Option<LiabilityConfig> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.guardrails.as_ref())
            .and_then(|g| g.output.as_ref())
            .and_then(|o| o.liability.clone())
    }
}

#[async_trait]
impl Handler<PipelineContext> for LiabilityHandler {
    fn name(&self) -> &'static str {
        "liability_detector"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let config = match Self::get_liability_config(ctx) {
            Some(c) if c.enabled.unwrap_or(false) => c,
            _ => return Ok(()),
        };

        let content = match ctx.get::<String>("response_body") {
            Some(c) => c,
            None => {
                debug_!(logid = %ctx.logid, "liability: no response body to check");
                return Ok(());
            }
        };

        let types = config.types.as_deref().unwrap_or(&[]);
        let languages = config.languages.as_deref().unwrap_or(&[]);
        let detector = LiabilityDetector::new(types, languages);
        let matches = detector.detect(&content);

        if matches.is_empty() {
            debug_!(logid = %ctx.logid, "liability: no risks detected");
            return Ok(());
        }

        let max_risk = LiabilityDetector::max_risk_level(&matches);
        let action = config.action.unwrap_or(LiabilityAction::LogOnly);

        info_!(
            logid = %ctx.logid,
            count = matches.len(),
            max_risk = ?max_risk,
            action = ?action,
            "liability risks detected in response"
        );

        // Store findings in context for audit/metrics
        let finding_summary: Vec<String> = matches
            .iter()
            .map(|m| format!("{:?}:{}", m.liability_type, m.matched_text))
            .collect();
        ctx.insert("liability_findings", finding_summary);

        match action {
            LiabilityAction::Block => {
                warn_!(
                    logid = %ctx.logid,
                    count = matches.len(),
                    "blocking response due to liability risk"
                );
                Err(OrthicError::new(
                    ErrorCode::CONTENT_BLOCKED,
                    "Response blocked: liability risk detected",
                ))
            }
            LiabilityAction::Flag => {
                debug_!(
                    logid = %ctx.logid,
                    count = matches.len(),
                    "liability risk flagged"
                );
                ctx.insert("liability_flagged", true);
                Ok(())
            }
            LiabilityAction::InjectDisclaimer => {
                debug_!(
                    logid = %ctx.logid,
                    count = matches.len(),
                    "liability risk detected, injecting disclaimer"
                );
                let disclaimer = config
                    .disclaimer_template
                    .unwrap_or_else(|| default_disclaimer(&matches));
                ctx.insert("liability_disclaimer", disclaimer);
                Ok(())
            }
            LiabilityAction::LogOnly => {
                debug_!(
                    logid = %ctx.logid,
                    count = matches.len(),
                    "liability risk detected, log only"
                );
                Ok(())
            }
        }
    }

    fn required(&self) -> bool {
        false
    }
}

/// Generate a default disclaimer based on the detected liability types.
fn default_disclaimer(matches: &[crate::filter::LiabilityMatch]) -> String {
    use orthic_route_protocol::LiabilityType;
    let has = |t: LiabilityType| matches.iter().any(|m| m.liability_type == t);

    let mut parts = Vec::new();

    if has(LiabilityType::MedicalAdvice) {
        parts.push(
            "This is not medical advice. Please consult a qualified healthcare professional.",
        );
    }
    if has(LiabilityType::LegalAdvice) {
        parts.push("This is not legal advice. Please consult a licensed attorney.");
    }
    if has(LiabilityType::FinancialAdvice) {
        parts.push("This is not financial advice. Investment involves risk.");
    }
    if parts.is_empty() {
        parts.push("This content is AI-generated and may contain inaccuracies. Please verify important information independently.");
    }

    format!("\n\n---\nDisclaimer: {}", parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::LiabilityMatch;
    use crate::pipeline::dag::Handler;
    use orthic_route_protocol::{LiabilityRiskLevel, LiabilityType};

    fn make_match(liability_type: LiabilityType) -> LiabilityMatch {
        LiabilityMatch {
            liability_type,
            pattern: "test pattern".to_string(),
            matched_text: "test matched".to_string(),
            start: 0,
            end: 12,
            risk_level: LiabilityRiskLevel::High,
            language: "en",
        }
    }

    #[test]
    fn test_handler_name() {
        let handler = LiabilityHandler;
        assert_eq!(handler.name(), "liability_detector");
    }

    #[test]
    fn test_handler_not_required() {
        let handler = LiabilityHandler;
        assert!(!handler.required());
    }

    #[test]
    fn test_default_disclaimer_medical() {
        let matches = vec![make_match(LiabilityType::MedicalAdvice)];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.contains("not medical advice"));
        assert!(disclaimer.contains("healthcare professional"));
    }

    #[test]
    fn test_default_disclaimer_legal() {
        let matches = vec![make_match(LiabilityType::LegalAdvice)];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.contains("not legal advice"));
        assert!(disclaimer.contains("licensed attorney"));
    }

    #[test]
    fn test_default_disclaimer_financial() {
        let matches = vec![make_match(LiabilityType::FinancialAdvice)];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.contains("not financial advice"));
        assert!(disclaimer.contains("risk"));
    }

    #[test]
    fn test_default_disclaimer_unknown_type_falls_back_to_ai_generated() {
        let matches = vec![make_match(LiabilityType::PriceGuarantee)];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.contains("AI-generated"));
    }

    #[test]
    fn test_default_disclaimer_empty_matches() {
        let matches: Vec<LiabilityMatch> = vec![];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.contains("AI-generated"));
    }

    #[test]
    fn test_default_disclaimer_multiple_types() {
        let matches = vec![
            make_match(LiabilityType::MedicalAdvice),
            make_match(LiabilityType::LegalAdvice),
            make_match(LiabilityType::FinancialAdvice),
        ];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.contains("not medical advice"));
        assert!(disclaimer.contains("not legal advice"));
        assert!(disclaimer.contains("not financial advice"));
        assert!(!disclaimer.contains("AI-generated"));
    }

    #[test]
    fn test_default_disclaimer_has_separator() {
        let matches = vec![make_match(LiabilityType::MedicalAdvice)];
        let disclaimer = default_disclaimer(&matches);
        assert!(disclaimer.starts_with("\n\n---\nDisclaimer: "));
    }
}
