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
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::OrthicNative);
    }

    #[test]
    fn test_x_orthic_format_openai() {
        let h = headers_with("x-orthic-format", "openai");
        assert_eq!(resolve(&h, "/v1/universal"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_accept_header_orthic() {
        let h = headers_with("accept", "application/vnd.orthic+json");
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::OrthicNative);
    }

    #[test]
    fn test_x_orthic_format_overrides_accept() {
        let mut h = headers_with("x-orthic-format", "openai");
        h.insert("accept", HeaderValue::from_static("application/vnd.orthic+json"));
        assert_eq!(resolve(&h, "/v1/universal"), ResponseFormat::OpenAI);
    }

    #[test]
    fn test_x_orthic_format_overrides_path() {
        let h = headers_with("x-orthic-format", "native");
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::OrthicNative);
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
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::Responses);
    }

    #[test]
    fn test_accept_header_responses() {
        let h = headers_with("accept", "application/vnd.openai.responses+json");
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::Responses);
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
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::Anthropic);
    }

    #[test]
    fn test_x_orthic_format_messages() {
        let h = headers_with("x-orthic-format", "messages");
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::Anthropic);
    }

    #[test]
    fn test_accept_header_anthropic() {
        let h = headers_with("accept", "application/vnd.anthropic+json");
        assert_eq!(resolve(&h, "/v1/chat/completions"), ResponseFormat::Anthropic);
    }

    #[test]
    fn test_x_orthic_format_overrides_messages_path() {
        let h = headers_with("x-orthic-format", "openai");
        assert_eq!(resolve(&h, "/v1/messages"), ResponseFormat::OpenAI);
    }
}
