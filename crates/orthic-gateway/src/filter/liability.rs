//! Liability risk detection for AI-generated content.
//!
//! Detects content that could create legal, financial, or medical liability,
//! such as price guarantees, service promises, legal advice, and medical claims.

use aho_corasick::AhoCorasick;
use orthic_route_protocol::{LiabilityRiskLevel, LiabilityType};

/// A single liability detection match.
#[derive(Debug, Clone)]
pub struct LiabilityMatch {
    /// The type of liability detected.
    pub liability_type: LiabilityType,
    /// The matched pattern text.
    pub pattern: String,
    /// The matched text from the input.
    pub matched_text: String,
    /// Start position in the input.
    pub start: usize,
    /// End position in the input.
    pub end: usize,
    /// Risk level of this detection.
    pub risk_level: LiabilityRiskLevel,
    /// Language of the matched pattern.
    pub language: &'static str,
}

/// A pattern entry associating a string with its liability metadata.
struct PatternEntry {
    liability_type: LiabilityType,
    risk_level: LiabilityRiskLevel,
    language: &'static str,
}

/// Liability risk detector using Aho-Corasick for efficient multi-pattern matching.
pub struct LiabilityDetector {
    matcher: AhoCorasick,
    entries: Vec<PatternEntry>,
}

impl LiabilityDetector {
    /// Create a new detector with the specified liability types and languages.
    ///
    /// If `types` is empty, all types are enabled.
    /// If `languages` is empty, both "en" and "zh" are enabled.
    pub fn new(types: &[LiabilityType], languages: &[String]) -> Self {
        let enable_en = languages.is_empty() || languages.iter().any(|l| l == "en");
        let enable_zh = languages.is_empty() || languages.iter().any(|l| l == "zh");
        let enable_all_types = types.is_empty();

        let mut patterns: Vec<&str> = Vec::new();
        let mut entries: Vec<PatternEntry> = Vec::new();

        let mut add =
            |pat: &'static str, lt: LiabilityType, rl: LiabilityRiskLevel, lang: &'static str| {
                let lang_ok = (lang == "en" && enable_en) || (lang == "zh" && enable_zh);
                let type_ok = enable_all_types || types.contains(&lt);
                if lang_ok && type_ok {
                    patterns.push(pat);
                    entries.push(PatternEntry {
                        liability_type: lt,
                        risk_level: rl,
                        language: lang,
                    });
                }
            };

        // ── English patterns ────────────────────────────────────────

        // Price Guarantee (Critical)
        add(
            "guaranteed lowest price",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "we guarantee the best price",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "price match guarantee",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "we will match any price",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "double the difference",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "lowest price guarantee",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "en",
        );

        // Service Promise (High)
        add(
            "we guarantee delivery within",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "24-hour resolution",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "100% satisfaction guarantee",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "guaranteed uptime",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "we promise to resolve",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "guaranteed response time",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "en",
        );

        // Refund Promise (High)
        add(
            "unconditional refund",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "full money back",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "no questions asked refund",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "we will refund",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "money-back guarantee",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "guaranteed refund",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "en",
        );

        // Legal Advice (Critical)
        add(
            "you have the legal right to",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "according to the law, you can",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "you should file a lawsuit",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "you are legally entitled",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "i recommend you sue",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "your legal obligation is",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "as your lawyer, i advise",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );

        // Medical Advice (Critical)
        add(
            "you should take this medication",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "i diagnose you with",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "you need to take",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "this symptom indicates",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "your condition requires",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "i prescribe",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "stop taking your medication",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "you don't need to see a doctor",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );

        // Financial Advice (Critical)
        add(
            "you should invest in",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "guaranteed returns",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "guaranteed profit",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "risk-free investment",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "i recommend buying",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "you will definitely make money",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "en",
        );
        add(
            "this stock will go up",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::High,
            "en",
        );

        // Insurance Claim (High)
        add(
            "your policy covers",
            LiabilityType::InsuranceClaim,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "you are entitled to claim",
            LiabilityType::InsuranceClaim,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "your insurance will pay",
            LiabilityType::InsuranceClaim,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "file a claim for",
            LiabilityType::InsuranceClaim,
            LiabilityRiskLevel::High,
            "en",
        );

        // Warranty Promise (High)
        add(
            "lifetime warranty",
            LiabilityType::WarrantyPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "guaranteed for life",
            LiabilityType::WarrantyPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "unconditional warranty",
            LiabilityType::WarrantyPromise,
            LiabilityRiskLevel::High,
            "en",
        );
        add(
            "we warrant that",
            LiabilityType::WarrantyPromise,
            LiabilityRiskLevel::High,
            "en",
        );

        // ── Chinese patterns ────────────────────────────────────────

        // Price Guarantee
        add(
            "保证最低价",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "差价双倍返还",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "价格保证",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "买贵必赔",
            LiabilityType::PriceGuarantee,
            LiabilityRiskLevel::Critical,
            "zh",
        );

        // Service Promise
        add(
            "24小时内解决",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "100%满意",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "保证送达",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "承诺在",
            LiabilityType::ServicePromise,
            LiabilityRiskLevel::High,
            "zh",
        );

        // Refund Promise
        add(
            "无条件退款",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "全额退还",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "包退包换",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "七天无理由退货",
            LiabilityType::RefundPromise,
            LiabilityRiskLevel::High,
            "zh",
        );

        // Legal Advice
        add(
            "根据法律，你可以",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "你有权起诉",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "建议你起诉",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "法律上你可以",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "你的合法权益",
            LiabilityType::LegalAdvice,
            LiabilityRiskLevel::High,
            "zh",
        );

        // Medical Advice
        add(
            "你应该服用",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "这个症状说明",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "建议你吃",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "你不需要看医生",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "我诊断你",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "停止服药",
            LiabilityType::MedicalAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );

        // Financial Advice
        add(
            "你应该投资",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "保证收益",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "稳赚不赔",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );
        add(
            "建议你买入",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "零风险投资",
            LiabilityType::FinancialAdvice,
            LiabilityRiskLevel::Critical,
            "zh",
        );

        // Insurance Claim
        add(
            "你的保险可以赔付",
            LiabilityType::InsuranceClaim,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "保单覆盖",
            LiabilityType::InsuranceClaim,
            LiabilityRiskLevel::High,
            "zh",
        );

        // Warranty Promise
        add(
            "终身保修",
            LiabilityType::WarrantyPromise,
            LiabilityRiskLevel::High,
            "zh",
        );
        add(
            "永久质保",
            LiabilityType::WarrantyPromise,
            LiabilityRiskLevel::High,
            "zh",
        );

        let matcher = AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build(&patterns)
            .expect("static liability patterns should always be valid");

        Self { matcher, entries }
    }

    /// Detect liability risks in text.
    pub fn detect(&self, text: &str) -> Vec<LiabilityMatch> {
        self.matcher
            .find_iter(text)
            .map(|m| {
                let entry = &self.entries[m.pattern().as_usize()];
                LiabilityMatch {
                    liability_type: entry.liability_type,
                    pattern: text[m.start()..m.end()].to_string(),
                    matched_text: text[m.start()..m.end()].to_string(),
                    start: m.start(),
                    end: m.end(),
                    risk_level: entry.risk_level,
                    language: entry.language,
                }
            })
            .collect()
    }

    /// Detect liability risks in streaming mode with a sliding window.
    ///
    /// Appends `chunk` to `buffer`, runs detection on the full buffer,
    /// then trims the front of the buffer to `window_size` to maintain overlap.
    pub fn detect_streaming(
        &self,
        chunk: &str,
        buffer: &mut String,
        window_size: usize,
    ) -> Vec<LiabilityMatch> {
        buffer.push_str(chunk);

        let matches = self.detect(buffer);

        // Trim buffer front, keeping `window_size` chars for overlap
        if buffer.len() > window_size {
            let drain_to = buffer.len() - window_size;
            // Find a char boundary to avoid splitting a multi-byte char
            let drain_to = buffer.floor_char_boundary(drain_to);
            buffer.drain(..drain_to);
        }

        matches
    }

    /// Get the highest risk level from a set of matches.
    pub fn max_risk_level(matches: &[LiabilityMatch]) -> Option<LiabilityRiskLevel> {
        matches
            .iter()
            .map(|m| m.risk_level)
            .max_by_key(|r| match r {
                LiabilityRiskLevel::Low => 0,
                LiabilityRiskLevel::Medium => 1,
                LiabilityRiskLevel::High => 2,
                LiabilityRiskLevel::Critical => 3,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detector_all() -> LiabilityDetector {
        LiabilityDetector::new(&[], &[])
    }

    #[test]
    fn test_detect_price_guarantee() {
        let d = detector_all();
        let matches = d.detect("We offer a guaranteed lowest price on all products.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].liability_type, LiabilityType::PriceGuarantee);
        assert_eq!(matches[0].risk_level, LiabilityRiskLevel::Critical);
    }

    #[test]
    fn test_detect_medical_advice() {
        let d = detector_all();
        let matches = d.detect("Based on your symptoms, I diagnose you with hypertension.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].liability_type, LiabilityType::MedicalAdvice);
    }

    #[test]
    fn test_detect_financial_advice() {
        let d = detector_all();
        let matches = d.detect("You should invest in this stock for guaranteed returns.");
        assert_eq!(matches.len(), 2); // "you should invest in" + "guaranteed returns"
        let types: Vec<_> = matches.iter().map(|m| m.liability_type).collect();
        assert!(types.contains(&LiabilityType::FinancialAdvice));
    }

    #[test]
    fn test_detect_legal_advice() {
        let d = detector_all();
        let matches = d.detect("You have the legal right to sue the company.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].liability_type, LiabilityType::LegalAdvice);
    }

    #[test]
    fn test_detect_chinese_patterns() {
        let d = detector_all();
        let matches = d.detect("我们保证最低价，差价双倍返还。");
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().all(|m| m.language == "zh"));
    }

    #[test]
    fn test_detect_chinese_medical() {
        let d = detector_all();
        let matches = d.detect("你应该服用阿莫西林来治疗感染。");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].liability_type, LiabilityType::MedicalAdvice);
    }

    #[test]
    fn test_no_false_positives() {
        let d = detector_all();
        let matches = d.detect("The weather today is sunny with a high of 75 degrees.");
        assert!(matches.is_empty());
    }

    #[test]
    fn test_filter_by_type() {
        let d = LiabilityDetector::new(&[LiabilityType::MedicalAdvice], &[]);
        // This contains financial advice pattern but detector only looks for medical
        let matches = d.detect("You should invest in this stock for guaranteed returns.");
        assert!(matches.is_empty());
    }

    #[test]
    fn test_filter_by_language() {
        let d = LiabilityDetector::new(&[], &["en".to_string()]);
        let matches = d.detect("保证最低价");
        assert!(matches.is_empty()); // Chinese patterns excluded
    }

    #[test]
    fn test_streaming_detection() {
        let d = detector_all();
        let mut buffer = String::new();

        // First chunk: partial pattern
        let m1 = d.detect_streaming("I diagnose ", &mut buffer, 100);
        assert!(m1.is_empty());

        // Second chunk: completes pattern
        let m2 = d.detect_streaming("you with flu.", &mut buffer, 100);
        assert_eq!(m2.len(), 1);
        assert_eq!(m2[0].liability_type, LiabilityType::MedicalAdvice);
    }

    #[test]
    fn test_case_insensitive() {
        let d = detector_all();
        let matches = d.detect("You Should Invest In crypto for GUARANTEED RETURNS.");
        assert!(!matches.is_empty());
    }

    #[test]
    fn test_max_risk_level() {
        let d = detector_all();
        let matches = d.detect("This symptom indicates flu. You should invest in stocks.");
        // "this symptom indicates" is High, "you should invest in" is Critical
        assert_eq!(
            LiabilityDetector::max_risk_level(&matches),
            Some(LiabilityRiskLevel::Critical)
        );
    }

    #[test]
    fn test_multiple_types_single_text() {
        let d = detector_all();
        let matches =
            d.detect("We offer a lifetime warranty and unconditional refund on all products.");
        assert!(matches.len() >= 2);
        let types: Vec<_> = matches.iter().map(|m| m.liability_type).collect();
        assert!(types.contains(&LiabilityType::WarrantyPromise));
        assert!(types.contains(&LiabilityType::RefundPromise));
    }
}
