//! OpenAI Moderation API client.
//!
//! Provides content moderation using OpenAI's moderation endpoint.
//! This API is free to use and checks for harmful content categories:
//! - hate, hate/threatening
//! - harassment, harassment/threatening
//! - self-harm, self-harm/intent, self-harm/instructions
//! - sexual, sexual/minors
//! - violence, violence/graphic

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::{debug_, error_};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// OpenAI Moderation API endpoint.
const OPENAI_MODERATION_URL: &str = "https://api.openai.com/v1/moderations";

/// Moderation categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModerationCategory {
    Hate,
    #[serde(rename = "hate/threatening")]
    HateThreatening,
    Harassment,
    #[serde(rename = "harassment/threatening")]
    HarassmentThreatening,
    #[serde(rename = "self-harm")]
    SelfHarm,
    #[serde(rename = "self-harm/intent")]
    SelfHarmIntent,
    #[serde(rename = "self-harm/instructions")]
    SelfHarmInstructions,
    Sexual,
    #[serde(rename = "sexual/minors")]
    SexualMinors,
    Violence,
    #[serde(rename = "violence/graphic")]
    ViolenceGraphic,
}

impl ModerationCategory {
    /// Get all categories.
    pub fn all() -> Vec<Self> {
        vec![
            Self::Hate,
            Self::HateThreatening,
            Self::Harassment,
            Self::HarassmentThreatening,
            Self::SelfHarm,
            Self::SelfHarmIntent,
            Self::SelfHarmInstructions,
            Self::Sexual,
            Self::SexualMinors,
            Self::Violence,
            Self::ViolenceGraphic,
        ]
    }

    /// Get the API field name for this category.
    pub fn api_name(&self) -> &'static str {
        match self {
            Self::Hate => "hate",
            Self::HateThreatening => "hate/threatening",
            Self::Harassment => "harassment",
            Self::HarassmentThreatening => "harassment/threatening",
            Self::SelfHarm => "self-harm",
            Self::SelfHarmIntent => "self-harm/intent",
            Self::SelfHarmInstructions => "self-harm/instructions",
            Self::Sexual => "sexual",
            Self::SexualMinors => "sexual/minors",
            Self::Violence => "violence",
            Self::ViolenceGraphic => "violence/graphic",
        }
    }
}

/// Request to OpenAI Moderation API.
#[derive(Debug, Serialize)]
struct ModerationRequest<'a> {
    input: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a str>,
}

/// Response from OpenAI Moderation API.
#[derive(Debug, Deserialize)]
struct ModerationApiResponse {
    results: Vec<ModerationResult>,
}

/// Single moderation result.
#[derive(Debug, Deserialize)]
struct ModerationResult {
    #[allow(dead_code)]
    flagged: bool,
    categories: ModerationCategories,
    category_scores: ModerationScores,
}

/// Category flags (true/false for each).
#[derive(Debug, Deserialize)]
struct ModerationCategories {
    hate: bool,
    #[serde(rename = "hate/threatening")]
    hate_threatening: bool,
    harassment: bool,
    #[serde(rename = "harassment/threatening")]
    harassment_threatening: bool,
    #[serde(rename = "self-harm")]
    self_harm: bool,
    #[serde(rename = "self-harm/intent")]
    self_harm_intent: bool,
    #[serde(rename = "self-harm/instructions")]
    self_harm_instructions: bool,
    sexual: bool,
    #[serde(rename = "sexual/minors")]
    sexual_minors: bool,
    violence: bool,
    #[serde(rename = "violence/graphic")]
    violence_graphic: bool,
}

/// Category scores (0.0 to 1.0).
#[derive(Debug, Deserialize)]
struct ModerationScores {
    hate: f64,
    #[serde(rename = "hate/threatening")]
    hate_threatening: f64,
    harassment: f64,
    #[serde(rename = "harassment/threatening")]
    harassment_threatening: f64,
    #[serde(rename = "self-harm")]
    self_harm: f64,
    #[serde(rename = "self-harm/intent")]
    self_harm_intent: f64,
    #[serde(rename = "self-harm/instructions")]
    self_harm_instructions: f64,
    sexual: f64,
    #[serde(rename = "sexual/minors")]
    sexual_minors: f64,
    violence: f64,
    #[serde(rename = "violence/graphic")]
    violence_graphic: f64,
}

/// A flagged category with its score.
#[derive(Debug, Clone)]
pub struct ModerationFlag {
    /// The category that was flagged.
    pub category: ModerationCategory,
    /// The confidence score (0.0 to 1.0).
    pub score: f64,
}

/// Result of moderation check.
#[derive(Debug, Clone)]
pub struct ModerationCheckResult {
    /// Whether any content was flagged.
    pub flagged: bool,
    /// List of flagged categories with scores.
    pub flags: Vec<ModerationFlag>,
}

impl ModerationCheckResult {
    /// Create an empty (not flagged) result.
    pub fn ok() -> Self {
        Self {
            flagged: false,
            flags: Vec::new(),
        }
    }

    /// Get the highest scoring category.
    pub fn highest_score(&self) -> Option<&ModerationFlag> {
        self.flags.iter().max_by(|a, b| {
            a.score
                .partial_cmp(&b.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// Get a summary of flagged categories.
    pub fn summary(&self) -> String {
        if self.flags.is_empty() {
            return "none".to_string();
        }
        self.flags
            .iter()
            .map(|f| format!("{}({:.2})", f.category.api_name(), f.score))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Error from moderation API.
#[derive(Debug, thiserror::Error)]
pub enum ModerationError {
    #[error("HTTP request failed: {0}")]
    Request(String),
    #[error("API error: {status} - {message}")]
    Api { status: u16, message: String },
    #[error("JSON parse error: {0}")]
    Parse(String),
    #[error("Timeout after {0}ms")]
    Timeout(u64),
    #[error("Missing API key")]
    MissingApiKey,
}

/// OpenAI Moderation client.
#[derive(Clone)]
pub struct OpenAIModerator {
    client: Arc<HttpClient>,
    api_key: String,
    model: Option<String>,
    timeout_ms: u64,
    /// Categories to check (empty = all).
    categories: Vec<ModerationCategory>,
    /// Threshold for flagging (default 0.5).
    threshold: f64,
}

impl OpenAIModerator {
    /// Create a new moderator with the given API key.
    pub fn new(api_key: impl Into<String>) -> Self {
        let mut http_connector = HttpConnector::new();
        http_connector.enforce_http(false);
        http_connector.set_connect_timeout(Some(Duration::from_secs(5)));

        let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        let client = Client::builder(TokioExecutor::new()).build(https_connector);

        Self {
            client: Arc::new(client),
            api_key: api_key.into(),
            model: None,
            timeout_ms: 5000,
            categories: Vec::new(), // Empty = check all
            threshold: 0.5,
        }
    }

    /// Set the model to use (default: text-moderation-latest).
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set the timeout in milliseconds.
    pub fn with_timeout(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }

    /// Set the categories to check (empty = all).
    pub fn with_categories(mut self, categories: Vec<ModerationCategory>) -> Self {
        self.categories = categories;
        self
    }

    /// Set the threshold for flagging (0.0 to 1.0).
    pub fn with_threshold(mut self, threshold: f64) -> Self {
        self.threshold = threshold.clamp(0.0, 1.0);
        self
    }

    /// Check content for harmful material.
    pub async fn check(&self, content: &str) -> Result<ModerationCheckResult, ModerationError> {
        if self.api_key.is_empty() {
            return Err(ModerationError::MissingApiKey);
        }

        let request_body = ModerationRequest {
            input: content,
            model: self.model.as_deref(),
        };

        let body = serde_json::to_vec(&request_body)
            .map_err(|e| ModerationError::Parse(e.to_string()))?;

        let http_request = hyper::Request::builder()
            .method("POST")
            .uri(OPENAI_MODERATION_URL)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", self.api_key))
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| ModerationError::Request(e.to_string()))?;

        debug_!(
            timeout_ms = self.timeout_ms,
            content_len = content.len(),
            "calling OpenAI moderation API"
        );

        let response = timeout(
            Duration::from_millis(self.timeout_ms),
            self.client.request(http_request),
        )
        .await
        .map_err(|_| ModerationError::Timeout(self.timeout_ms))?
        .map_err(|e| ModerationError::Request(e.to_string()))?;

        let status = response.status().as_u16();
        let body = response
            .into_body()
            .collect()
            .await
            .map_err(|e| ModerationError::Request(e.to_string()))?
            .to_bytes();

        if status != 200 {
            let message = String::from_utf8_lossy(&body).to_string();
            error_!(status = status, message = %message, "moderation API error");
            return Err(ModerationError::Api { status, message });
        }

        let api_response: ModerationApiResponse =
            serde_json::from_slice(&body).map_err(|e| ModerationError::Parse(e.to_string()))?;

        // Process the first result
        let result = api_response
            .results
            .into_iter()
            .next()
            .ok_or_else(|| ModerationError::Parse("empty results".to_string()))?;

        // Build list of flagged categories
        let mut flags = Vec::new();
        let scores = self.extract_scores(&result.category_scores);
        let categories_to_check = if self.categories.is_empty() {
            ModerationCategory::all()
        } else {
            self.categories.clone()
        };

        for category in categories_to_check {
            if let Some(&score) = scores.get(&category) {
                // Check if flagged by API or above threshold
                let is_flagged = self.is_category_flagged(&result.categories, &category);
                if is_flagged || score >= self.threshold {
                    flags.push(ModerationFlag { category, score });
                }
            }
        }

        let flagged = !flags.is_empty();
        if flagged {
            debug_!(
                flagged = flagged,
                flags = %flags.iter().map(|f| f.category.api_name()).collect::<Vec<_>>().join(", "),
                "content flagged by moderation"
            );
        }

        Ok(ModerationCheckResult { flagged, flags })
    }

    /// Extract scores into a map.
    fn extract_scores(&self, scores: &ModerationScores) -> HashMap<ModerationCategory, f64> {
        let mut map = HashMap::new();
        map.insert(ModerationCategory::Hate, scores.hate);
        map.insert(ModerationCategory::HateThreatening, scores.hate_threatening);
        map.insert(ModerationCategory::Harassment, scores.harassment);
        map.insert(
            ModerationCategory::HarassmentThreatening,
            scores.harassment_threatening,
        );
        map.insert(ModerationCategory::SelfHarm, scores.self_harm);
        map.insert(ModerationCategory::SelfHarmIntent, scores.self_harm_intent);
        map.insert(
            ModerationCategory::SelfHarmInstructions,
            scores.self_harm_instructions,
        );
        map.insert(ModerationCategory::Sexual, scores.sexual);
        map.insert(ModerationCategory::SexualMinors, scores.sexual_minors);
        map.insert(ModerationCategory::Violence, scores.violence);
        map.insert(
            ModerationCategory::ViolenceGraphic,
            scores.violence_graphic,
        );
        map
    }

    /// Check if a category is flagged.
    fn is_category_flagged(
        &self,
        categories: &ModerationCategories,
        category: &ModerationCategory,
    ) -> bool {
        match category {
            ModerationCategory::Hate => categories.hate,
            ModerationCategory::HateThreatening => categories.hate_threatening,
            ModerationCategory::Harassment => categories.harassment,
            ModerationCategory::HarassmentThreatening => categories.harassment_threatening,
            ModerationCategory::SelfHarm => categories.self_harm,
            ModerationCategory::SelfHarmIntent => categories.self_harm_intent,
            ModerationCategory::SelfHarmInstructions => categories.self_harm_instructions,
            ModerationCategory::Sexual => categories.sexual,
            ModerationCategory::SexualMinors => categories.sexual_minors,
            ModerationCategory::Violence => categories.violence,
            ModerationCategory::ViolenceGraphic => categories.violence_graphic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_moderation_category_api_name() {
        assert_eq!(ModerationCategory::Hate.api_name(), "hate");
        assert_eq!(
            ModerationCategory::HateThreatening.api_name(),
            "hate/threatening"
        );
        assert_eq!(ModerationCategory::SelfHarm.api_name(), "self-harm");
        assert_eq!(
            ModerationCategory::SexualMinors.api_name(),
            "sexual/minors"
        );
    }

    #[test]
    fn test_moderation_check_result_ok() {
        let result = ModerationCheckResult::ok();
        assert!(!result.flagged);
        assert!(result.flags.is_empty());
        assert_eq!(result.summary(), "none");
    }

    #[test]
    fn test_moderation_check_result_flagged() {
        let result = ModerationCheckResult {
            flagged: true,
            flags: vec![
                ModerationFlag {
                    category: ModerationCategory::Hate,
                    score: 0.9,
                },
                ModerationFlag {
                    category: ModerationCategory::Violence,
                    score: 0.7,
                },
            ],
        };

        assert!(result.flagged);
        assert_eq!(result.flags.len(), 2);
        assert!(result.summary().contains("hate"));
        assert!(result.summary().contains("violence"));

        let highest = result.highest_score().unwrap();
        assert_eq!(highest.category, ModerationCategory::Hate);
        assert_eq!(highest.score, 0.9);
    }

    fn install_crypto_provider() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    #[test]
    fn test_moderator_builder() {
        install_crypto_provider();
        let moderator = OpenAIModerator::new("test-key")
            .with_model("text-moderation-stable")
            .with_timeout(10000)
            .with_threshold(0.8)
            .with_categories(vec![ModerationCategory::Hate, ModerationCategory::Violence]);

        assert_eq!(moderator.api_key, "test-key");
        assert_eq!(moderator.model, Some("text-moderation-stable".to_string()));
        assert_eq!(moderator.timeout_ms, 10000);
        assert_eq!(moderator.threshold, 0.8);
        assert_eq!(moderator.categories.len(), 2);
    }

    #[test]
    fn test_threshold_clamp() {
        install_crypto_provider();
        let moderator = OpenAIModerator::new("key").with_threshold(1.5);
        assert_eq!(moderator.threshold, 1.0);

        let moderator = OpenAIModerator::new("key").with_threshold(-0.5);
        assert_eq!(moderator.threshold, 0.0);
    }

    #[tokio::test]
    async fn test_missing_api_key() {
        install_crypto_provider();
        let moderator = OpenAIModerator::new("");
        let result = moderator.check("test content").await;
        assert!(matches!(result, Err(ModerationError::MissingApiKey)));
    }
}
