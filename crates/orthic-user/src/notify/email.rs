//! Email sending service.
//!
//! Provides email sending abstraction with SMTP implementation.

use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Escape HTML special characters to prevent XSS attacks.
///
/// This function escapes the following characters:
/// - `&` -> `&amp;`
/// - `<` -> `&lt;`
/// - `>` -> `&gt;`
/// - `"` -> `&quot;`
/// - `'` -> `&#x27;`
fn escape_html(s: &str) -> String {
    let mut output = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#x27;"),
            _ => output.push(c),
        }
    }
    output
}

/// Email message to be sent.
#[derive(Debug, Clone)]
pub struct EmailMessage {
    /// Recipient email address.
    pub to: String,

    /// Email subject.
    pub subject: String,

    /// HTML body content.
    pub html_body: String,

    /// Plain text body (fallback).
    pub text_body: String,
}

/// Email template types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailTemplate {
    /// Email verification template.
    EmailVerification,

    /// Password reset template.
    PasswordReset,

    /// Welcome email after registration.
    Welcome,

    /// Login notification.
    LoginNotification,

    /// MFA enabled notification.
    MfaEnabled,
}

impl EmailTemplate {
    /// Get subject line for the template.
    pub fn subject(&self) -> &'static str {
        match self {
            EmailTemplate::EmailVerification => "Verify your email address",
            EmailTemplate::PasswordReset => "Reset your password",
            EmailTemplate::Welcome => "Welcome to Orthic",
            EmailTemplate::LoginNotification => "New login to your account",
            EmailTemplate::MfaEnabled => "Two-factor authentication enabled",
        }
    }

    /// Render template with variables.
    pub fn render(&self, vars: &HashMap<String, String>) -> (String, String) {
        match self {
            EmailTemplate::EmailVerification => {
                // URLs need special handling: we escape for HTML attribute context
                let link = vars
                    .get("verification_link")
                    .map(|s| escape_html(s))
                    .unwrap_or_default();
                let expires = vars
                    .get("expires_in")
                    .map(|s| escape_html(s))
                    .unwrap_or_else(|| "24 hours".to_string());

                let html = format!(
                    r#"<!DOCTYPE html>
<html>
<head><meta charset="utf-8"></head>
<body style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; padding: 20px;">
    <h2>Verify your email address</h2>
    <p>Click the button below to verify your email address:</p>
    <p style="margin: 30px 0;">
        <a href="{link}" style="background-color: #4F46E5; color: white; padding: 12px 24px; text-decoration: none; border-radius: 6px; display: inline-block;">
            Verify Email
        </a>
    </p>
    <p style="color: #666; font-size: 14px;">This link will expire in {expires}.</p>
    <p style="color: #666; font-size: 14px;">If you didn't create an account, you can safely ignore this email.</p>
    <hr style="border: none; border-top: 1px solid #eee; margin: 30px 0;">
    <p style="color: #999; font-size: 12px;">© Orthic</p>
</body>
</html>"#
                );

                let text = format!(
                    "Verify your email address\n\n\
                    Click the link below to verify your email:\n{link}\n\n\
                    This link will expire in {expires}.\n\n\
                    If you didn't create an account, you can safely ignore this email."
                );

                (html, text)
            }

            EmailTemplate::PasswordReset => {
                let link = vars
                    .get("reset_link")
                    .map(|s| escape_html(s))
                    .unwrap_or_default();
                let expires = vars
                    .get("expires_in")
                    .map(|s| escape_html(s))
                    .unwrap_or_else(|| "1 hour".to_string());

                let html = format!(
                    r#"<!DOCTYPE html>
<html>
<head><meta charset="utf-8"></head>
<body style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; padding: 20px;">
    <h2>Reset your password</h2>
    <p>We received a request to reset your password. Click the button below to create a new password:</p>
    <p style="margin: 30px 0;">
        <a href="{link}" style="background-color: #4F46E5; color: white; padding: 12px 24px; text-decoration: none; border-radius: 6px; display: inline-block;">
            Reset Password
        </a>
    </p>
    <p style="color: #666; font-size: 14px;">This link will expire in {expires}.</p>
    <p style="color: #666; font-size: 14px;">If you didn't request a password reset, you can safely ignore this email.</p>
    <hr style="border: none; border-top: 1px solid #eee; margin: 30px 0;">
    <p style="color: #999; font-size: 12px;">© Orthic</p>
</body>
</html>"#
                );

                let text = format!(
                    "Reset your password\n\n\
                    Click the link below to reset your password:\n{link}\n\n\
                    This link will expire in {expires}.\n\n\
                    If you didn't request this, you can safely ignore this email."
                );

                (html, text)
            }

            EmailTemplate::Welcome => {
                let name = vars
                    .get("name")
                    .map(|s| escape_html(s))
                    .unwrap_or_else(|| "there".to_string());

                let html = format!(
                    r#"<!DOCTYPE html>
<html>
<head><meta charset="utf-8"></head>
<body style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; padding: 20px;">
    <h2>Welcome to Orthic!</h2>
    <p>Hi {name},</p>
    <p>Thank you for signing up. We're excited to have you on board!</p>
    <p>Get started by exploring our platform and setting up your first project.</p>
    <hr style="border: none; border-top: 1px solid #eee; margin: 30px 0;">
    <p style="color: #999; font-size: 12px;">© Orthic</p>
</body>
</html>"#
                );

                let text = format!(
                    "Welcome to Orthic!\n\n\
                    Hi {name},\n\n\
                    Thank you for signing up. We're excited to have you on board!\n\n\
                    Get started by exploring our platform."
                );

                (html, text)
            }

            EmailTemplate::LoginNotification => {
                let time = vars
                    .get("login_time")
                    .map(|s| escape_html(s))
                    .unwrap_or_default();
                let ip = vars
                    .get("ip_address")
                    .map(|s| escape_html(s))
                    .unwrap_or_else(|| "Unknown".to_string());
                let device = vars
                    .get("device")
                    .map(|s| escape_html(s))
                    .unwrap_or_else(|| "Unknown device".to_string());

                let html = format!(
                    r#"<!DOCTYPE html>
<html>
<head><meta charset="utf-8"></head>
<body style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; padding: 20px;">
    <h2>New login to your account</h2>
    <p>We detected a new login to your Orthic account:</p>
    <ul style="color: #666;">
        <li><strong>Time:</strong> {time}</li>
        <li><strong>IP Address:</strong> {ip}</li>
        <li><strong>Device:</strong> {device}</li>
    </ul>
    <p>If this was you, you can ignore this email.</p>
    <p style="color: #dc2626;">If you didn't log in, please secure your account immediately.</p>
    <hr style="border: none; border-top: 1px solid #eee; margin: 30px 0;">
    <p style="color: #999; font-size: 12px;">© Orthic</p>
</body>
</html>"#
                );

                let text = format!(
                    "New login to your account\n\n\
                    We detected a new login:\n\
                    - Time: {time}\n\
                    - IP: {ip}\n\
                    - Device: {device}\n\n\
                    If this wasn't you, please secure your account."
                );

                (html, text)
            }

            EmailTemplate::MfaEnabled => {
                let html = r#"<!DOCTYPE html>
<html>
<head><meta charset="utf-8"></head>
<body style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; padding: 20px;">
    <h2>Two-factor authentication enabled</h2>
    <p>Two-factor authentication has been enabled on your Orthic account.</p>
    <p>From now on, you'll need to enter a verification code from your authenticator app when signing in.</p>
    <p style="color: #666; font-size: 14px;">If you didn't enable this, please contact support immediately.</p>
    <hr style="border: none; border-top: 1px solid #eee; margin: 30px 0;">
    <p style="color: #999; font-size: 12px;">© Orthic</p>
</body>
</html>"#.to_string();

                let text = "Two-factor authentication enabled\n\n\
                    Two-factor authentication has been enabled on your account.\n\
                    You'll need to enter a code from your authenticator app when signing in.\n\n\
                    If you didn't enable this, contact support immediately."
                    .to_string();

                (html, text)
            }
        }
    }
}

/// Email sender error.
#[derive(Debug, thiserror::Error)]
pub enum EmailError {
    #[error("Failed to send email: {0}")]
    SendFailed(String),

    #[error("Invalid recipient: {0}")]
    InvalidRecipient(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Template error: {0}")]
    TemplateError(String),
}

/// Email sender trait.
#[async_trait]
pub trait EmailSender: Send + Sync {
    /// Send an email message.
    async fn send(&self, message: EmailMessage) -> Result<(), EmailError>;

    /// Send a templated email.
    async fn send_template(
        &self,
        to: &str,
        template: EmailTemplate,
        vars: HashMap<String, String>,
    ) -> Result<(), EmailError> {
        let (html_body, text_body) = template.render(&vars);
        self.send(EmailMessage {
            to: to.to_string(),
            subject: template.subject().to_string(),
            html_body,
            text_body,
        })
        .await
    }
}

// ============================================================
// SMTP Email Sender
// ============================================================

#[cfg(feature = "email")]
pub use smtp::SmtpEmailSender;

#[cfg(feature = "email")]
mod smtp {
    use super::*;
    use lettre::{
        message::{header::ContentType, MultiPart, SinglePart},
        transport::smtp::authentication::Credentials,
        AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    };

    /// SMTP email sender configuration.
    #[derive(Debug, Clone)]
    pub struct SmtpConfig {
        /// SMTP server host.
        pub host: String,

        /// SMTP server port (587 for TLS, 465 for SSL).
        pub port: u16,

        /// SMTP username.
        pub username: String,

        /// SMTP password.
        pub password: String,

        /// Sender email address.
        pub from_email: String,

        /// Sender display name.
        pub from_name: String,

        /// Use STARTTLS (port 587) or implicit TLS (port 465).
        pub use_starttls: bool,
    }

    impl Default for SmtpConfig {
        fn default() -> Self {
            Self {
                host: "smtp.gmail.com".to_string(),
                port: 587,
                username: String::new(),
                password: String::new(),
                from_email: "noreply@example.com".to_string(),
                from_name: "Orthic".to_string(),
                use_starttls: true,
            }
        }
    }

    /// SMTP email sender using lettre.
    pub struct SmtpEmailSender {
        config: SmtpConfig,
        transport: AsyncSmtpTransport<Tokio1Executor>,
    }

    impl SmtpEmailSender {
        /// Create a new SMTP email sender.
        pub fn new(config: SmtpConfig) -> Result<Self, EmailError> {
            let creds = Credentials::new(config.username.clone(), config.password.clone());

            let transport = if config.use_starttls {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
                    .map_err(|e| EmailError::ConfigError(e.to_string()))?
                    .port(config.port)
                    .credentials(creds)
                    .build()
            } else {
                AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)
                    .map_err(|e| EmailError::ConfigError(e.to_string()))?
                    .port(config.port)
                    .credentials(creds)
                    .build()
            };

            Ok(Self { config, transport })
        }
    }

    #[async_trait]
    impl EmailSender for SmtpEmailSender {
        async fn send(&self, message: EmailMessage) -> Result<(), EmailError> {
            let from = format!("{} <{}>", self.config.from_name, self.config.from_email)
                .parse()
                .map_err(|e| EmailError::ConfigError(format!("Invalid from address: {}", e)))?;

            let to = message
                .to
                .parse()
                .map_err(|e| EmailError::InvalidRecipient(format!("{}: {}", message.to, e)))?;

            let email = Message::builder()
                .from(from)
                .to(to)
                .subject(&message.subject)
                .multipart(
                    MultiPart::alternative()
                        .singlepart(
                            SinglePart::builder()
                                .header(ContentType::TEXT_PLAIN)
                                .body(message.text_body),
                        )
                        .singlepart(
                            SinglePart::builder()
                                .header(ContentType::TEXT_HTML)
                                .body(message.html_body),
                        ),
                )
                .map_err(|e| EmailError::SendFailed(e.to_string()))?;

            self.transport
                .send(email)
                .await
                .map_err(|e| EmailError::SendFailed(e.to_string()))?;

            Ok(())
        }
    }
}

// ============================================================
// Mock Email Sender (for testing)
// ============================================================

/// Mock email sender that stores sent emails in memory.
#[derive(Clone, Default)]
pub struct MockEmailSender {
    sent_emails: Arc<Mutex<Vec<EmailMessage>>>,
}

impl MockEmailSender {
    /// Create a new mock email sender.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get all sent emails.
    pub fn get_sent_emails(&self) -> Vec<EmailMessage> {
        self.sent_emails
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Get the last sent email.
    pub fn get_last_email(&self) -> Option<EmailMessage> {
        self.sent_emails
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last()
            .cloned()
    }

    /// Clear all sent emails.
    pub fn clear(&self) {
        self.sent_emails
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Get count of sent emails.
    pub fn count(&self) -> usize {
        self.sent_emails
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }
}

#[async_trait]
impl EmailSender for MockEmailSender {
    async fn send(&self, message: EmailMessage) -> Result<(), EmailError> {
        self.sent_emails
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(message);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_html() {
        assert_eq!(escape_html("Hello"), "Hello");
        assert_eq!(
            escape_html("<script>alert('xss')</script>"),
            "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;"
        );
        assert_eq!(escape_html("a & b"), "a &amp; b");
        assert_eq!(escape_html("\"quoted\""), "&quot;quoted&quot;");
        assert_eq!(escape_html(""), "");
    }

    #[test]
    fn test_template_escapes_html_in_name() {
        let mut vars = HashMap::new();
        vars.insert(
            "name".to_string(),
            "<script>alert('xss')</script>".to_string(),
        );

        let (html, _text) = EmailTemplate::Welcome.render(&vars);

        // Should NOT contain the raw script tag
        assert!(!html.contains("<script>"));
        // Should contain escaped version
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn test_email_template_subjects() {
        assert_eq!(
            EmailTemplate::EmailVerification.subject(),
            "Verify your email address"
        );
        assert_eq!(
            EmailTemplate::PasswordReset.subject(),
            "Reset your password"
        );
        assert_eq!(EmailTemplate::Welcome.subject(), "Welcome to Orthic");
    }

    #[test]
    fn test_email_template_render_verification() {
        let mut vars = HashMap::new();
        vars.insert(
            "verification_link".to_string(),
            "https://example.com/verify?token=abc123".to_string(),
        );
        vars.insert("expires_in".to_string(), "24 hours".to_string());

        let (html, text) = EmailTemplate::EmailVerification.render(&vars);

        assert!(html.contains("https://example.com/verify?token=abc123"));
        assert!(html.contains("24 hours"));
        assert!(text.contains("https://example.com/verify?token=abc123"));
    }

    #[test]
    fn test_email_template_render_password_reset() {
        let mut vars = HashMap::new();
        vars.insert(
            "reset_link".to_string(),
            "https://example.com/reset?token=xyz".to_string(),
        );

        let (html, text) = EmailTemplate::PasswordReset.render(&vars);

        assert!(html.contains("https://example.com/reset?token=xyz"));
        assert!(text.contains("Reset your password"));
    }

    #[tokio::test]
    async fn test_mock_email_sender() {
        let sender = MockEmailSender::new();

        let message = EmailMessage {
            to: "user@example.com".to_string(),
            subject: "Test".to_string(),
            html_body: "<p>Test</p>".to_string(),
            text_body: "Test".to_string(),
        };

        sender.send(message.clone()).await.unwrap();

        assert_eq!(sender.count(), 1);
        let last = sender.get_last_email().unwrap();
        assert_eq!(last.to, "user@example.com");
    }

    #[tokio::test]
    async fn test_mock_email_sender_template() {
        let sender = MockEmailSender::new();

        let mut vars = HashMap::new();
        vars.insert(
            "verification_link".to_string(),
            "https://example.com/verify".to_string(),
        );

        sender
            .send_template("user@example.com", EmailTemplate::EmailVerification, vars)
            .await
            .unwrap();

        let last = sender.get_last_email().unwrap();
        assert_eq!(last.subject, "Verify your email address");
        assert!(last.html_body.contains("https://example.com/verify"));
    }
}
