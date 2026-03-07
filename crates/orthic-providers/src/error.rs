//! Provider error types.

use orthic_common::{ErrorCode, OrthicError};

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("request failed: {0}")]
    Request(String),
    #[error("conversion failed: {0}")]
    Conversion(String),
    #[error("auth failed: {0}")]
    Auth(String),
    #[error("rate limited")]
    RateLimited,
    #[error("timeout")]
    Timeout,
    #[error("unavailable: {0}")]
    Unavailable(String),
}

impl From<ProviderError> for OrthicError {
    fn from(e: ProviderError) -> Self {
        let (code, msg) = match &e {
            ProviderError::Request(s) => (ErrorCode::PROVIDER_ERROR, s.clone()),
            ProviderError::Conversion(s) => (ErrorCode::INVALID_PARAM, s.clone()),
            ProviderError::Auth(s) => (ErrorCode::PROVIDER_ERROR, format!("auth failed: {}", s)),
            ProviderError::RateLimited => (
                ErrorCode::PROVIDER_RATE_LIMITED,
                "provider rate limited".to_string(),
            ),
            ProviderError::Timeout => (ErrorCode::PROVIDER_TIMEOUT, "provider timeout".to_string()),
            ProviderError::Unavailable(s) => (ErrorCode::PROVIDER_UNAVAILABLE, s.clone()),
        };
        OrthicError::new(code, msg)
    }
}

impl ProviderError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Request(_) => 502,
            Self::Conversion(_) => 400,
            Self::Auth(_) => 401,
            Self::RateLimited => 429,
            Self::Timeout => 504,
            Self::Unavailable(_) => 503,
        }
    }

    /// Machine-readable error code.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Request(_) => "provider_error",
            Self::Conversion(_) => "conversion_failed",
            Self::Auth(_) => "provider_auth_failed",
            Self::RateLimited => "provider_rate_limited",
            Self::Timeout => "provider_timeout",
            Self::Unavailable(_) => "provider_unavailable",
        }
    }
}
