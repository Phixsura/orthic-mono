//! Response format negotiation.
//!
//! Resolves the desired response format from request headers and endpoint path.
//! Supports OpenAI Chat Completions format (default) and Orthic Native format.

use http::HeaderMap;

/// Response wire format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    /// OpenAI Chat Completions format: choices[] wrapper, content as string.
    OpenAI,
    /// Orthic Native format: flat UniversalResponse, ContentBlock array.
    OrthicNative,
    /// OpenAI Responses API format: output[] Items, status field.
    Responses,
    /// Anthropic Messages API format: content[] array, stop_reason field.
    Anthropic,
}

impl ResponseFormat {
    /// Content-Type header value for this format.
    pub fn content_type(&self) -> &'static str {
        match self {
            Self::OpenAI | Self::Responses | Self::Anthropic => "application/json",
            Self::OrthicNative => "application/vnd.orthic+json",
        }
    }
}

/// Resolve response format from request headers and endpoint path.
///
/// Priority (highest to lowest):
/// 1. `X-Orthic-Format` header: "native" | "openai"
/// 2. `Accept` header: "application/vnd.orthic+json"
/// 3. Endpoint path: `/v1/universal` → Native, `/v1/chat/completions` → OpenAI
/// 4. Default → OpenAI (backward compatible)
pub fn resolve(headers: &HeaderMap, path: &str) -> ResponseFormat {
    // 1. Explicit X-Orthic-Format header
    if let Some(fmt) = headers.get("x-orthic-format").and_then(|v| v.to_str().ok()) {
        match fmt.to_lowercase().as_str() {
            "native" | "orthic" => return ResponseFormat::OrthicNative,
            "openai" | "chat_completions" => return ResponseFormat::OpenAI,
            "responses" => return ResponseFormat::Responses,
            "anthropic" | "messages" => return ResponseFormat::Anthropic,
            _ => {} // fall through
        }
    }

    // 2. Accept header
    if let Some(accept) = headers.get("accept").and_then(|v| v.to_str().ok()) {
        if accept.contains("application/vnd.orthic+json") {
            return ResponseFormat::OrthicNative;
        }
        if accept.contains("application/vnd.openai.responses+json") {
            return ResponseFormat::Responses;
        }
        if accept.contains("application/vnd.anthropic+json") {
            return ResponseFormat::Anthropic;
        }
    }

    // 3. Endpoint path
    match path {
        "/v1/universal" => ResponseFormat::OrthicNative,
        "/v1/responses" => ResponseFormat::Responses,
        "/v1/messages" => ResponseFormat::Anthropic,
        _ => ResponseFormat::OpenAI,
    }
}

/// Resolve conversion policy from `X-Orthic-Conversion-Policy` header.
///
/// Returns `Err` with the unknown value when an unrecognized policy is requested.
/// Returns `Ok(Graceful)` when no header is present.
pub fn resolve_conversion_policy(
    headers: &HeaderMap,
) -> Result<orthic_providers::ConversionPolicy, String> {
    match headers
        .get("x-orthic-conversion-policy")
        .and_then(|v| v.to_str().ok())
    {
        Some(s) => match s.to_lowercase().as_str() {
            "strict" => Ok(orthic_providers::ConversionPolicy::Strict),
            "graceful" => Ok(orthic_providers::ConversionPolicy::Graceful),
            "silent" => Ok(orthic_providers::ConversionPolicy::Silent),
            _ => Err(s.to_string()),
        },
        None => Ok(orthic_providers::ConversionPolicy::Graceful),
    }
}

/// API version identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiVersion(pub &'static str);

impl ApiVersion {
    pub const V2026_03_01: Self = Self("2026-03-01");
    pub const LATEST: Self = Self::V2026_03_01;
}

/// Resolve API version from `X-Orthic-Version` header.
///
/// Returns `Err` with the unknown version string when an unrecognized version is requested.
/// Returns `Ok(LATEST)` when no header is present.
pub fn resolve_version(headers: &HeaderMap) -> Result<ApiVersion, String> {
    match headers
        .get("x-orthic-version")
        .and_then(|v| v.to_str().ok())
    {
        Some("2026-03-01") => Ok(ApiVersion::V2026_03_01),
        Some(unknown) => Err(unknown.to_string()),
        None => Ok(ApiVersion::LATEST),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::header::HeaderValue;

    fn headers_with(key: &str, value: &str) -> HeaderMap {
        let mut map = HeaderMap::new();
        map.insert(
            http::header::HeaderName::from_bytes(key.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
        map
    }

    #[test]
    fn test_default_is_openai() {
        let h = HeaderMap::new();
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_universal_path_defaults_to_native() {
        let h = HeaderMap::new();
        assert_eq!(resolve(&h, "/v1/universal"), ResponseFormat::OrthicNative);
    }

    #[test]
    fn test_x_orthic_format_native() {
        let h = headers_with("x-orthic-format", "native");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::OrthicNative
        );
    }

    #[test]
    fn test_x_orthic_format_openai() {
        let h = headers_with("x-orthic-format", "openai");
        assert_eq!(resolve(&h, "/v1/universal"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_accept_header_orthic() {
        let h = headers_with("accept", "application/vnd.orthic+json");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::OrthicNative
        );
    }

    #[test]
    fn test_x_orthic_format_overrides_accept() {
        let mut h = headers_with("x-orthic-format", "openai");
        h.insert(
            "accept",
            HeaderValue::from_static("application/vnd.orthic+json"),
        );
        assert_eq!(resolve(&h, "/v1/universal"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_x_orthic_format_overrides_path() {
        let h = headers_with("x-orthic-format", "native");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::OrthicNative
        );
    }

    #[test]
    fn test_content_type_values() {
        assert_eq!(ResponseFormat::OpenAI.content_type(), "application/json");
        assert_eq!(
            ResponseFormat::OrthicNative.content_type(),
            "application/vnd.orthic+json"
        );
        assert_eq!(ResponseFormat::Responses.content_type(), "application/json");
        assert_eq!(ResponseFormat::Anthropic.content_type(), "application/json");
    }

    #[test]
    fn test_responses_path_default() {
        let h = HeaderMap::new();
        assert_eq!(resolve(&h, "/v1/responses"), ResponseFormat::Responses);
    }

    #[test]
    fn test_x_orthic_format_responses() {
        let h = headers_with("x-orthic-format", "responses");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::Responses
        );
    }

    #[test]
    fn test_accept_header_responses() {
        let h = headers_with("accept", "application/vnd.openai.responses+json");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::Responses
        );
    }

    #[test]
    fn test_x_orthic_format_overrides_responses_path() {
        let h = headers_with("x-orthic-format", "openai");
        assert_eq!(resolve(&h, "/v1/responses"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_messages_path_defaults_to_anthropic() {
        let h = HeaderMap::new();
        assert_eq!(resolve(&h, "/v1/messages"), ResponseFormat::Anthropic);
    }

    #[test]
    fn test_x_orthic_format_anthropic() {
        let h = headers_with("x-orthic-format", "anthropic");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::Anthropic
        );
    }

    #[test]
    fn test_x_orthic_format_messages() {
        let h = headers_with("x-orthic-format", "messages");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::Anthropic
        );
    }

    #[test]
    fn test_accept_header_anthropic() {
        let h = headers_with("accept", "application/vnd.anthropic+json");
        assert_eq!(
            resolve(&h, "/v1/chat/completions"),
            ResponseFormat::Anthropic
        );
    }

    #[test]
    fn test_x_orthic_format_overrides_messages_path() {
        let h = headers_with("x-orthic-format", "openai");
        assert_eq!(resolve(&h, "/v1/messages"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_resolve_version_known() {
        let h = headers_with("x-orthic-version", "2026-03-01");
        assert_eq!(resolve_version(&h).unwrap(), ApiVersion::V2026_03_01);
    }

    #[test]
    fn test_resolve_version_no_header() {
        let h = HeaderMap::new();
        assert_eq!(resolve_version(&h).unwrap(), ApiVersion::LATEST);
    }

    #[test]
    fn test_resolve_version_unknown_rejected() {
        let h = headers_with("x-orthic-version", "2025-01-01");
        let result = resolve_version(&h);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "2025-01-01");
    }

    #[test]
    fn test_resolve_conversion_policy_strict() {
        let h = headers_with("x-orthic-conversion-policy", "strict");
        assert_eq!(
            resolve_conversion_policy(&h).unwrap(),
            orthic_providers::ConversionPolicy::Strict
        );
    }

    #[test]
    fn test_resolve_conversion_policy_silent() {
        let h = headers_with("x-orthic-conversion-policy", "silent");
        assert_eq!(
            resolve_conversion_policy(&h).unwrap(),
            orthic_providers::ConversionPolicy::Silent
        );
    }

    #[test]
    fn test_resolve_conversion_policy_default() {
        let h = HeaderMap::new();
        assert_eq!(
            resolve_conversion_policy(&h).unwrap(),
            orthic_providers::ConversionPolicy::Graceful
        );
    }

    #[test]
    fn test_resolve_conversion_policy_unknown_rejected() {
        let h = headers_with("x-orthic-conversion-policy", "stric");
        let result = resolve_conversion_policy(&h);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "stric");
    }

    #[test]
    fn test_resolve_conversion_policy_case_insensitive() {
        let h = headers_with("x-orthic-conversion-policy", "STRICT");
        assert_eq!(
            resolve_conversion_policy(&h).unwrap(),
            orthic_providers::ConversionPolicy::Strict
        );
    }
}
