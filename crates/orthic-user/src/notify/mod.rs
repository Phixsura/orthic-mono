//! Notification services for email and SMS.
//!
//! This module provides abstractions for sending:
//! - Emails (SMTP, or mock for testing)
//! - SMS (Twilio, Aliyun, or mock for testing)
//!
//! # Feature Flags
//!
//! - `email`: Enables SMTP email sending via `lettre`
//! - `sms`: Enables HTTP-based SMS providers

mod email;
mod sms;

pub use email::{EmailMessage, EmailSender, EmailTemplate};
pub use sms::{SmsSender, SmsMessage};

#[cfg(feature = "email")]
pub use email::SmtpEmailSender;

#[cfg(feature = "sms")]
pub use sms::{TwilioSmsSender, AliyunSmsSender};

// Mock implementations for testing (always available)
pub use email::MockEmailSender;
pub use sms::MockSmsSender;
