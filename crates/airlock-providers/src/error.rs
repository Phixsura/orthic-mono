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
