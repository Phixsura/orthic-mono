//! SMS sending service.
//!
//! Provides SMS sending abstraction with multiple provider implementations:
//! - Twilio (international)
//! - Aliyun (China)

use async_trait::async_trait;
#[cfg(feature = "sms")]
use orthic_telemetry::error_;
use std::sync::{Arc, Mutex};

/// SMS message to be sent.
#[derive(Debug, Clone)]
pub struct SmsMessage {
    /// Recipient phone number (E.164 format, e.g., +1234567890).
    pub to: String,

    /// Message content.
    pub content: String,
}

/// SMS sender error.
#[derive(Debug, thiserror::Error)]
pub enum SmsError {
    #[error("Failed to send SMS: {0}")]
    SendFailed(String),

    #[error("Invalid phone number: {0}")]
    InvalidPhoneNumber(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Rate limited: try again in {0} seconds")]
    RateLimited(u64),

    #[error("Insufficient balance")]
    InsufficientBalance,
}

/// SMS sender trait.
#[async_trait]
pub trait SmsSender: Send + Sync {
    /// Send an SMS message.
    async fn send(&self, message: SmsMessage) -> Result<String, SmsError>;

    /// Send a verification code.
    async fn send_verification_code(&self, phone: &str, code: &str) -> Result<String, SmsError> {
        let content = format!("Your verification code is: {}. Valid for 5 minutes.", code);
        self.send(SmsMessage {
            to: phone.to_string(),
            content,
        })
        .await
    }
}

// ============================================================
// Twilio SMS Sender
// ============================================================

#[cfg(feature = "sms")]
pub use twilio::TwilioSmsSender;

#[cfg(feature = "sms")]
mod twilio {
    use super::*;
    use reqwest::Client;
    use serde::Deserialize;

    /// Twilio SMS configuration.
    #[derive(Debug, Clone)]
    pub struct TwilioConfig {
        /// Twilio Account SID.
        pub account_sid: String,

        /// Twilio Auth Token.
        pub auth_token: String,

        /// Sender phone number or Messaging Service SID.
        pub from_number: String,
    }

    /// Twilio API response.
    #[allow(dead_code)]
    #[derive(Debug, Deserialize)]
    struct TwilioResponse {
        sid: Option<String>,
        status: Option<String>,
        error_code: Option<i32>,
        error_message: Option<String>,
    }

    /// Twilio SMS sender.
    pub struct TwilioSmsSender {
        config: TwilioConfig,
        client: Client,
    }

    impl TwilioSmsSender {
        /// Create a new Twilio SMS sender.
        pub fn new(config: TwilioConfig) -> Self {
            Self {
                config,
                client: Client::new(),
            }
        }
    }

    #[async_trait]
    impl SmsSender for TwilioSmsSender {
        async fn send(&self, message: SmsMessage) -> Result<String, SmsError> {
            let url = format!(
                "https://api.twilio.com/2010-04-01/Accounts/{}/Messages.json",
                self.config.account_sid
            );

            let params = [
                ("To", message.to.as_str()),
                ("From", self.config.from_number.as_str()),
                ("Body", message.content.as_str()),
            ];

            let response = self
                .client
                .post(&url)
                .basic_auth(&self.config.account_sid, Some(&self.config.auth_token))
                .form(&params)
                .send()
                .await
                .map_err(|e| SmsError::SendFailed(e.to_string()))?;

            let status = response.status();
            let body: TwilioResponse = response
                .json()
                .await
                .map_err(|e| SmsError::SendFailed(e.to_string()))?;

            if status.is_success() {
                Ok(body.sid.unwrap_or_else(|| "unknown".to_string()))
            } else {
                let error_msg = body
                    .error_message
                    .unwrap_or_else(|| format!("Twilio error code: {:?}", body.error_code));
                Err(SmsError::SendFailed(error_msg))
            }
        }
    }
}

// ============================================================
// Aliyun SMS Sender
// ============================================================

#[cfg(feature = "sms")]
pub use aliyun::AliyunSmsSender;

#[cfg(feature = "sms")]
mod aliyun {
    use super::*;
    use chrono::Utc;
    use hmac::{Hmac, Mac};
    use reqwest::Client;
    use serde::Deserialize;
    use sha1::Sha1;
    use std::collections::BTreeMap;

    /// Aliyun SMS configuration.
    #[derive(Debug, Clone)]
    pub struct AliyunConfig {
        /// Access Key ID.
        pub access_key_id: String,

        /// Access Key Secret.
        pub access_key_secret: String,

        /// SMS signature name.
        pub sign_name: String,

        /// Template code for verification.
        pub template_code: String,

        /// Region (default: cn-hangzhou).
        pub region: String,
    }

    impl Default for AliyunConfig {
        fn default() -> Self {
            Self {
                access_key_id: String::new(),
                access_key_secret: String::new(),
                sign_name: String::new(),
                template_code: String::new(),
                region: "cn-hangzhou".to_string(),
            }
        }
    }

    /// Aliyun API response.
    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct AliyunResponse {
        code: String,
        message: String,
        biz_id: Option<String>,
    }

    /// Aliyun SMS sender.
    pub struct AliyunSmsSender {
        config: AliyunConfig,
        client: Client,
    }

    impl AliyunSmsSender {
        /// Create a new Aliyun SMS sender.
        pub fn new(config: AliyunConfig) -> Self {
            Self {
                config,
                client: Client::new(),
            }
        }

        /// Generate signature for Aliyun API.
        fn sign(&self, params: &BTreeMap<String, String>) -> String {
            let mut query_string = String::new();
            for (key, value) in params {
                if !query_string.is_empty() {
                    query_string.push('&');
                }
                query_string.push_str(&urlencoding::encode(key));
                query_string.push('=');
                query_string.push_str(&urlencoding::encode(value));
            }

            let string_to_sign = format!("POST&%2F&{}", urlencoding::encode(&query_string));

            // Aliyun requires HMAC-SHA1 with key = access_key_secret + "&"
            let key = format!("{}&", self.config.access_key_secret);

            type HmacSha1 = Hmac<Sha1>;
            // HMAC-SHA1 accepts keys of any size, but we handle the error case anyway
            let mut mac = match HmacSha1::new_from_slice(key.as_bytes()) {
                Ok(m) => m,
                Err(_) => {
                    // This should never happen for HMAC-SHA1, but return empty signature
                    // to fail authentication gracefully rather than panic
                    error_!("Failed to initialize HMAC-SHA1 with key");
                    return String::new();
                }
            };
            mac.update(string_to_sign.as_bytes());
            base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                mac.finalize().into_bytes(),
            )
        }
    }

    #[async_trait]
    impl SmsSender for AliyunSmsSender {
        async fn send(&self, message: SmsMessage) -> Result<String, SmsError> {
            // Remove country code for China numbers
            let phone = if message.to.starts_with("+86") {
                message.to.trim_start_matches("+86")
            } else {
                &message.to
            };

            let timestamp = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            let nonce = uuid::Uuid::new_v4().to_string();

            let mut params = BTreeMap::new();
            params.insert("Action".to_string(), "SendSms".to_string());
            params.insert("Version".to_string(), "2017-05-25".to_string());
            params.insert("Format".to_string(), "JSON".to_string());
            params.insert("AccessKeyId".to_string(), self.config.access_key_id.clone());
            params.insert("SignatureMethod".to_string(), "HMAC-SHA1".to_string());
            params.insert("SignatureVersion".to_string(), "1.0".to_string());
            params.insert("SignatureNonce".to_string(), nonce);
            params.insert("Timestamp".to_string(), timestamp);
            params.insert("RegionId".to_string(), self.config.region.clone());
            params.insert("PhoneNumbers".to_string(), phone.to_string());
            params.insert("SignName".to_string(), self.config.sign_name.clone());
            params.insert(
                "TemplateCode".to_string(),
                self.config.template_code.clone(),
            );
            // Use serde_json to properly escape content and prevent JSON injection
            let template_param = serde_json::json!({ "code": message.content }).to_string();
            params.insert("TemplateParam".to_string(), template_param);

            let signature = self.sign(&params);
            params.insert("Signature".to_string(), signature);

            let url = "https://dysmsapi.aliyuncs.com/";

            let response = self
                .client
                .post(url)
                .form(&params)
                .send()
                .await
                .map_err(|e| SmsError::SendFailed(e.to_string()))?;

            let body: AliyunResponse = response
                .json()
                .await
                .map_err(|e| SmsError::SendFailed(e.to_string()))?;

            if body.code == "OK" {
                Ok(body.biz_id.unwrap_or_else(|| "unknown".to_string()))
            } else if body.code == "isv.BUSINESS_LIMIT_CONTROL" {
                Err(SmsError::RateLimited(60))
            } else if body.code == "isv.AMOUNT_NOT_ENOUGH" {
                Err(SmsError::InsufficientBalance)
            } else {
                Err(SmsError::SendFailed(format!(
                    "{}: {}",
                    body.code, body.message
                )))
            }
        }

        async fn send_verification_code(
            &self,
            phone: &str,
            code: &str,
        ) -> Result<String, SmsError> {
            // For Aliyun, we just send the code as content since the template handles formatting
            self.send(SmsMessage {
                to: phone.to_string(),
                content: code.to_string(),
            })
            .await
        }
    }
}

// ============================================================
// Mock SMS Sender (for testing)
// ============================================================

/// Mock SMS sender that stores sent messages in memory.
#[derive(Clone, Default)]
pub struct MockSmsSender {
    sent_messages: Arc<Mutex<Vec<SmsMessage>>>,
    /// Simulate failure for specific numbers.
    fail_numbers: Arc<Mutex<Vec<String>>>,
}

impl MockSmsSender {
    /// Create a new mock SMS sender.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get all sent messages.
    pub fn get_sent_messages(&self) -> Vec<SmsMessage> {
        self.sent_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Get the last sent message.
    pub fn get_last_message(&self) -> Option<SmsMessage> {
        self.sent_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last()
            .cloned()
    }

    /// Clear all sent messages.
    pub fn clear(&self) {
        self.sent_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Get count of sent messages.
    pub fn count(&self) -> usize {
        self.sent_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Add a number that should fail.
    pub fn add_fail_number(&self, number: &str) {
        self.fail_numbers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(number.to_string());
    }
}

#[async_trait]
impl SmsSender for MockSmsSender {
    async fn send(&self, message: SmsMessage) -> Result<String, SmsError> {
        // Check if number should fail
        if self
            .fail_numbers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&message.to)
        {
            return Err(SmsError::SendFailed("Simulated failure".to_string()));
        }

        self.sent_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(message);
        Ok(format!("mock_msg_{}", uuid::Uuid::new_v4()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_sms_sender() {
        let sender = MockSmsSender::new();

        let message = SmsMessage {
            to: "+1234567890".to_string(),
            content: "Test message".to_string(),
        };

        let msg_id = sender.send(message.clone()).await.unwrap();
        assert!(msg_id.starts_with("mock_msg_"));

        assert_eq!(sender.count(), 1);
        let last = sender.get_last_message().unwrap();
        assert_eq!(last.to, "+1234567890");
    }

    #[tokio::test]
    async fn test_mock_sms_sender_verification_code() {
        let sender = MockSmsSender::new();

        sender
            .send_verification_code("+1234567890", "123456")
            .await
            .unwrap();

        let last = sender.get_last_message().unwrap();
        assert!(last.content.contains("123456"));
    }

    #[tokio::test]
    async fn test_mock_sms_sender_fail_number() {
        let sender = MockSmsSender::new();
        sender.add_fail_number("+1111111111");

        let result = sender
            .send(SmsMessage {
                to: "+1111111111".to_string(),
                content: "Test".to_string(),
            })
            .await;

        assert!(result.is_err());
        assert!(matches!(result, Err(SmsError::SendFailed(_))));
    }
}
