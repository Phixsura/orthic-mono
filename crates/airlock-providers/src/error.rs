//! Provider error types.

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("request failed: {0}")]
    Request(String),
    #[error("auth failed: {0}")]
    Auth(String),
    #[error("rate limited")]
    RateLimited,
    #[error("timeout")]
    Timeout,
    #[error("unavailable: {0}")]
    Unavailable(String),
}

impl ProviderError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Request(_) => 502,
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
            Self::Auth(_) => "provider_auth_failed",
            Self::RateLimited => "provider_rate_limited",
            Self::Timeout => "provider_timeout",
            Self::Unavailable(_) => "provider_unavailable",
        }
    }
}
