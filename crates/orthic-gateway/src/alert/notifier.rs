//! Alert notification system for budget and cost alerts.
//!
//! Sends webhook and Slack notifications when budget thresholds are
//! exceeded, with cooldown-based deduplication to prevent alert storms.

use bytes::Bytes;
use dashmap::DashMap;
use http_body_util::Full;
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::{debug_, error_, info_};
use std::sync::Arc;
use std::time::{Duration, Instant};

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Alert severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSeverity {
    /// Budget approaching threshold.
    Warning,
    /// Budget exceeded.
    Critical,
}

impl AlertSeverity {
    fn as_str(&self) -> &'static str {
        match self {
            AlertSeverity::Warning => "warning",
            AlertSeverity::Critical => "critical",
        }
    }
}

/// Alert event payload.
#[derive(Debug, Clone)]
pub struct AlertEvent {
    pub workspace_id: String,
    pub route_id: String,
    pub severity: AlertSeverity,
    pub alert_type: String,
    pub message: String,
    pub current_usage: f64,
    pub limit: f64,
    pub threshold: f64,
}

/// Alert notifier with cooldown deduplication.
///
/// Sends notifications to webhook and Slack endpoints when budget
/// thresholds are exceeded. Uses per-key cooldown tracking to
/// suppress duplicate alerts within the configured window.
pub struct AlertNotifier {
    /// Cooldown tracking: key -> last alert time.
    cooldowns: DashMap<String, Instant>,
    /// HTTP client for webhooks (connection pooled).
    client: Arc<HttpClient>,
}

impl AlertNotifier {
    /// Create a new alert notifier.
    ///
    /// Panics if TLS root certificates cannot be loaded.
    pub fn new() -> Self {
        Self::try_new().expect("failed to create alert notifier - check TLS root certificates")
    }

    /// Try to create a new alert notifier, returning an error if TLS setup fails.
    pub fn try_new() -> Result<Self, String> {
        let mut http_connector = HttpConnector::new();
        http_connector.enforce_http(false);
        http_connector.set_connect_timeout(Some(Duration::from_secs(5)));

        let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .map_err(|e| format!("failed to load TLS root certificates: {}", e))?
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        let client = Client::builder(TokioExecutor::new()).build(https_connector);

        Ok(Self {
            cooldowns: DashMap::new(),
            client: Arc::new(client),
        })
    }

    /// Check if an alert should be sent (respecting cooldown).
    ///
    /// Returns true if no previous alert exists for this key, or
    /// the cooldown period has elapsed since the last alert.
    fn should_alert(&self, key: &str, cooldown: Duration) -> bool {
        if let Some(last) = self.cooldowns.get(key) {
            if last.elapsed() < cooldown {
                return false;
            }
        }
        self.cooldowns.insert(key.to_string(), Instant::now());
        true
    }

    /// Build JSON payload for a budget alert webhook.
    fn build_webhook_payload(event: &AlertEvent) -> Vec<u8> {
        let payload = serde_json::json!({
            "type": "budget_alert",
            "severity": event.severity.as_str(),
            "workspace_id": event.workspace_id,
            "route_id": event.route_id,
            "alert_type": event.alert_type,
            "message": event.message,
            "current_usage_usd": event.current_usage / 1_000_000.0,
            "limit_usd": event.limit / 1_000_000.0,
            "threshold": event.threshold,
            "timestamp": chrono::Utc::now().to_rfc3339(),
        });
        // Serialization of a known-good json! value will not fail
        serde_json::to_vec(&payload).unwrap_or_default()
    }

    /// Build JSON payload for a Slack notification.
    fn build_slack_payload(event: &AlertEvent, channel: Option<&str>) -> Vec<u8> {
        let severity_emoji = match event.severity {
            AlertSeverity::Warning => ":warning:",
            AlertSeverity::Critical => ":rotating_light:",
        };

        let usage_pct = if event.limit > 0.0 {
            (event.current_usage / event.limit) * 100.0
        } else {
            0.0
        };

        let text = format!(
            "{} *Budget Alert* - {}\nWorkspace: `{}`\nRoute: `{}`\nUsage: ${:.2} / ${:.2} ({:.0}%)",
            severity_emoji,
            event.message,
            event.workspace_id,
            event.route_id,
            event.current_usage / 1_000_000.0,
            event.limit / 1_000_000.0,
            usage_pct,
        );

        let mut payload = serde_json::json!({ "text": text });
        if let Some(ch) = channel {
            payload["channel"] = serde_json::json!(ch);
        }
        serde_json::to_vec(&payload).unwrap_or_default()
    }

    /// Send an HTTP POST request with a JSON body.
    async fn post(&self, url: &str, body: Vec<u8>) -> Result<(), String> {
        let request = hyper::Request::builder()
            .method("POST")
            .uri(url)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| format!("failed to build request: {}", e))?;

        let response = tokio::time::timeout(Duration::from_secs(10), self.client.request(request))
            .await
            .map_err(|_| "alert webhook request timed out".to_string())?
            .map_err(|e| format!("alert webhook request failed: {}", e))?;

        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(format!("alert webhook returned status {}", status))
        }
    }

    /// Send alert to a webhook URL.
    pub async fn send_webhook(&self, url: &str, event: &AlertEvent) -> Result<(), String> {
        let body = Self::build_webhook_payload(event);
        match self.post(url, body).await {
            Ok(()) => {
                info_!(url = %url, "alert webhook sent successfully");
                Ok(())
            }
            Err(e) => {
                error_!(url = %url, error = %e, "failed to send alert webhook");
                Err(e)
            }
        }
    }

    /// Send Slack notification.
    pub async fn send_slack(
        &self,
        webhook_url: &str,
        channel: Option<&str>,
        event: &AlertEvent,
    ) -> Result<(), String> {
        let body = Self::build_slack_payload(event, channel);
        match self.post(webhook_url, body).await {
            Ok(()) => {
                info_!(url = %webhook_url, "slack alert sent successfully");
                Ok(())
            }
            Err(e) => {
                error_!(url = %webhook_url, error = %e, "failed to send slack alert");
                Err(e)
            }
        }
    }

    /// Process a budget alert event, sending notifications to configured channels.
    ///
    /// Respects cooldown to avoid repeated alerts for the same condition.
    /// Notifications are sent to the primary webhook URL and all configured channels.
    pub async fn notify(
        &self,
        event: &AlertEvent,
        webhook_url: Option<&str>,
        channels: &[orthic_route_protocol::AlertChannel],
        cooldown: Duration,
    ) {
        let cooldown_key = format!(
            "{}:{}:{}",
            event.workspace_id, event.alert_type, event.threshold
        );

        if !self.should_alert(&cooldown_key, cooldown) {
            debug_!(
                workspace_id = %event.workspace_id,
                alert_type = %event.alert_type,
                "alert suppressed by cooldown"
            );
            return;
        }

        // Send to primary webhook
        if let Some(url) = webhook_url {
            let _ = self.send_webhook(url, event).await;
        }

        // Send to configured channels
        for channel in channels {
            match channel {
                orthic_route_protocol::AlertChannel::Webhook { url } => {
                    let _ = self.send_webhook(url, event).await;
                }
                orthic_route_protocol::AlertChannel::Slack {
                    webhook_url,
                    channel,
                } => {
                    let _ = self
                        .send_slack(webhook_url, channel.as_deref(), event)
                        .await;
                }
            }
        }
    }

    /// Cleanup expired cooldown entries to prevent unbounded memory growth.
    pub fn cleanup_expired(&self, max_age: Duration) {
        self.cooldowns.retain(|_, v| v.elapsed() < max_age);
    }
}

impl Default for AlertNotifier {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install_crypto_provider() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    #[test]
    fn test_cooldown_suppression() {
        install_crypto_provider();
        let notifier = AlertNotifier::try_new().unwrap();
        let cooldown = Duration::from_secs(3600);

        // First call should pass
        assert!(notifier.should_alert("test:budget:0.8", cooldown));

        // Second call within cooldown should be suppressed
        assert!(!notifier.should_alert("test:budget:0.8", cooldown));

        // Different key should pass
        assert!(notifier.should_alert("test:budget:0.95", cooldown));
    }

    #[test]
    fn test_cooldown_expiry() {
        install_crypto_provider();
        let notifier = AlertNotifier::try_new().unwrap();

        // Use zero-duration cooldown so it expires immediately
        let cooldown = Duration::from_secs(0);

        assert!(notifier.should_alert("test:key", cooldown));

        // With zero cooldown, next call should also pass
        assert!(notifier.should_alert("test:key", cooldown));
    }

    #[test]
    fn test_alert_event_creation() {
        let event = AlertEvent {
            workspace_id: "ws_123".to_string(),
            route_id: "route_456".to_string(),
            severity: AlertSeverity::Warning,
            alert_type: "budget_threshold".to_string(),
            message: "Budget usage reached 80% of limit".to_string(),
            current_usage: 80_000_000.0, // $80 in micro_cents
            limit: 100_000_000.0,        // $100 in micro_cents
            threshold: 0.8,
        };

        assert_eq!(event.workspace_id, "ws_123");
        assert_eq!(event.severity, AlertSeverity::Warning);
        assert!((event.threshold - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn test_webhook_payload_format() {
        let event = AlertEvent {
            workspace_id: "ws_test".to_string(),
            route_id: "route_test".to_string(),
            severity: AlertSeverity::Critical,
            alert_type: "budget_exceeded".to_string(),
            message: "Budget exceeded".to_string(),
            current_usage: 110_000_000.0,
            limit: 100_000_000.0,
            threshold: 1.0,
        };

        let body = AlertNotifier::build_webhook_payload(&event);
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(payload["type"], "budget_alert");
        assert_eq!(payload["severity"], "critical");
        assert_eq!(payload["workspace_id"], "ws_test");
        assert_eq!(payload["route_id"], "route_test");
        // $110 in USD (110_000_000 micro_cents / 1_000_000)
        assert!((payload["current_usage_usd"].as_f64().unwrap() - 110.0).abs() < 0.01);
        assert!((payload["limit_usd"].as_f64().unwrap() - 100.0).abs() < 0.01);
        assert!(payload["timestamp"].as_str().is_some());
    }

    #[test]
    fn test_slack_payload_format() {
        let event = AlertEvent {
            workspace_id: "ws_test".to_string(),
            route_id: "route_test".to_string(),
            severity: AlertSeverity::Warning,
            alert_type: "budget_threshold".to_string(),
            message: "80% threshold".to_string(),
            current_usage: 80_000_000.0,
            limit: 100_000_000.0,
            threshold: 0.8,
        };

        let body = AlertNotifier::build_slack_payload(&event, Some("#alerts"));
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert!(payload["text"].as_str().unwrap().contains(":warning:"));
        assert!(payload["text"].as_str().unwrap().contains("Budget Alert"));
        assert_eq!(payload["channel"], "#alerts");
    }

    #[test]
    fn test_slack_payload_no_channel() {
        let event = AlertEvent {
            workspace_id: "ws_test".to_string(),
            route_id: "route_test".to_string(),
            severity: AlertSeverity::Critical,
            alert_type: "budget_exceeded".to_string(),
            message: "Exceeded".to_string(),
            current_usage: 110_000_000.0,
            limit: 100_000_000.0,
            threshold: 1.0,
        };

        let body = AlertNotifier::build_slack_payload(&event, None);
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert!(payload["text"]
            .as_str()
            .unwrap()
            .contains(":rotating_light:"));
        assert!(payload.get("channel").is_none());
    }

    #[test]
    fn test_cleanup_expired() {
        install_crypto_provider();
        let notifier = AlertNotifier::try_new().unwrap();

        // Insert some entries
        notifier
            .cooldowns
            .insert("key1".to_string(), Instant::now());
        notifier
            .cooldowns
            .insert("key2".to_string(), Instant::now());
        assert_eq!(notifier.cooldowns.len(), 2);

        // Cleanup with a very large max_age should retain all
        notifier.cleanup_expired(Duration::from_secs(3600));
        assert_eq!(notifier.cooldowns.len(), 2);

        // Cleanup with zero max_age should remove all
        notifier.cleanup_expired(Duration::from_secs(0));
        assert_eq!(notifier.cooldowns.len(), 0);
    }

    #[test]
    fn test_severity_as_str() {
        assert_eq!(AlertSeverity::Warning.as_str(), "warning");
        assert_eq!(AlertSeverity::Critical.as_str(), "critical");
    }
}
