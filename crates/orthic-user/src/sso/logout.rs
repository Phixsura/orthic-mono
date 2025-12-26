//! Single Logout (SLO) implementation for SSO.
//!
//! Supports:
//! - SAML 2.0 Single Logout (HTTP-Redirect binding)
//! - OIDC RP-Initiated Logout
//!
//! # SAML Single Logout Flow
//!
//! 1. SP sends LogoutRequest to IdP
//! 2. IdP terminates sessions and sends LogoutResponse
//! 3. SP processes LogoutResponse and completes logout
//!
//! # OIDC Logout Flow
//!
//! 1. RP redirects to IdP's end_session_endpoint
//! 2. IdP terminates session and redirects back
//! 3. RP completes local logout

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::{DateTime, Utc};
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::Write;

use crate::error::AuthError;
use crate::types::{IdentityProvider, SsoProtocol};

// ============================================================
// Logout Request/Response Types
// ============================================================

/// Logout request for SSO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogoutRequest {
    /// Protocol (SAML or OIDC).
    pub protocol: SsoProtocol,

    /// Identity provider ID.
    pub idp_id: String,

    /// User's subject/name ID.
    pub subject: String,

    /// Session index (SAML).
    pub session_index: Option<String>,

    /// Post-logout redirect URL.
    pub post_logout_redirect_uri: Option<String>,

    /// State parameter for CSRF protection.
    pub state: Option<String>,
}

/// Logout response from IdP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogoutResponse {
    /// Whether logout was successful.
    pub success: bool,

    /// Redirect URL after logout.
    pub redirect_url: Option<String>,

    /// Error message if logout failed.
    pub error: Option<String>,

    /// State parameter (should match request).
    pub state: Option<String>,
}

// ============================================================
// SAML Logout
// ============================================================

/// SAML LogoutRequest generator.
pub struct SamlLogoutRequest {
    /// Request ID.
    pub id: String,

    /// Issue instant.
    pub issue_instant: DateTime<Utc>,

    /// SP entity ID (issuer).
    pub issuer: String,

    /// IdP SLO URL.
    pub destination: String,

    /// User's name ID.
    pub name_id: String,

    /// Name ID format.
    pub name_id_format: String,

    /// Session index.
    pub session_index: Option<String>,
}

impl SamlLogoutRequest {
    /// Create a new SAML LogoutRequest.
    pub fn new(
        issuer: String,
        destination: String,
        name_id: String,
        name_id_format: Option<String>,
        session_index: Option<String>,
    ) -> Self {
        Self {
            id: format!("_logout_{}", uuid::Uuid::new_v4()),
            issue_instant: Utc::now(),
            issuer,
            destination,
            name_id,
            name_id_format: name_id_format.unwrap_or_else(|| {
                "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress".to_string()
            }),
            session_index,
        }
    }

    /// Generate the LogoutRequest XML.
    pub fn to_xml(&self) -> String {
        let session_index_xml = self
            .session_index
            .as_ref()
            .map(|idx| format!(r#"<samlp:SessionIndex>{}</samlp:SessionIndex>"#, idx))
            .unwrap_or_default();

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<samlp:LogoutRequest xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol"
    xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion"
    ID="{}"
    Version="2.0"
    IssueInstant="{}"
    Destination="{}">
    <saml:Issuer>{}</saml:Issuer>
    <saml:NameID Format="{}">{}</saml:NameID>
    {}
</samlp:LogoutRequest>"#,
            self.id,
            self.issue_instant.format("%Y-%m-%dT%H:%M:%SZ"),
            self.destination,
            self.issuer,
            self.name_id_format,
            self.name_id,
            session_index_xml
        )
    }

    /// Generate the logout URL with encoded request.
    pub fn to_url(&self, relay_state: Option<&str>) -> Result<String, AuthError> {
        let xml = self.to_xml();

        // Compress with DEFLATE
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(xml.as_bytes())
            .map_err(|e| AuthError::Internal(format!("Failed to compress: {}", e)))?;
        let compressed = encoder
            .finish()
            .map_err(|e| AuthError::Internal(format!("Failed to finish compression: {}", e)))?;

        // Base64 encode
        let encoded = BASE64.encode(&compressed);

        // URL encode
        let saml_request = urlencoding::encode(&encoded);

        // Build URL
        let mut url = format!(
            "{}?SAMLRequest={}",
            self.destination, saml_request
        );

        if let Some(state) = relay_state {
            url.push_str(&format!("&RelayState={}", urlencoding::encode(state)));
        }

        Ok(url)
    }
}

/// Parse SAML LogoutResponse.
pub fn parse_saml_logout_response(
    response_b64: &str,
    expected_request_id: Option<&str>,
) -> Result<SamlLogoutResponseInfo, AuthError> {
    // Decode base64
    let response_xml = BASE64
        .decode(response_b64)
        .map_err(|e| AuthError::SsoFailed(format!("Invalid LogoutResponse encoding: {}", e)))?;

    let response_str = String::from_utf8(response_xml)
        .map_err(|e| AuthError::SsoFailed(format!("Invalid LogoutResponse UTF-8: {}", e)))?;

    // Extract fields (simplified parsing)
    let success = response_str.contains("Success") ||
                  response_str.contains("urn:oasis:names:tc:SAML:2.0:status:Success");

    let in_response_to = extract_xml_attr(&response_str, "LogoutResponse", "InResponseTo");

    // Verify InResponseTo if expected
    if let (Some(expected), Some(ref actual)) = (expected_request_id, &in_response_to) {
        if expected != actual {
            return Err(AuthError::SsoFailed(format!(
                "LogoutResponse InResponseTo mismatch: expected {}, got {}",
                expected, actual
            )));
        }
    }

    Ok(SamlLogoutResponseInfo {
        success,
        in_response_to,
        issuer: extract_xml_value(&response_str, "Issuer"),
    })
}

/// Parsed SAML LogoutResponse information.
#[derive(Debug, Clone)]
pub struct SamlLogoutResponseInfo {
    /// Whether logout was successful.
    pub success: bool,

    /// Request ID this responds to.
    pub in_response_to: Option<String>,

    /// IdP issuer.
    pub issuer: Option<String>,
}

// Helper functions for XML parsing
fn extract_xml_value(xml: &str, tag: &str) -> Option<String> {
    for prefix in &["saml:", "samlp:", ""] {
        let open_tag = format!("<{}{}", prefix, tag);
        if let Some(start) = xml.find(&open_tag) {
            let after_open = &xml[start..];
            if let Some(gt) = after_open.find('>') {
                let content_start = start + gt + 1;
                let close_tag = format!("</{}{}>", prefix, tag);
                if let Some(end) = xml[content_start..].find(&close_tag) {
                    let value = xml[content_start..content_start + end].trim();
                    if !value.is_empty() {
                        return Some(value.to_string());
                    }
                }
            }
        }
    }
    None
}

fn extract_xml_attr(xml: &str, element: &str, attr: &str) -> Option<String> {
    for prefix in &["saml:", "samlp:", ""] {
        let open_tag = format!("<{}{}", prefix, element);
        if let Some(start) = xml.find(&open_tag) {
            let after_open = &xml[start..];
            if let Some(gt) = after_open.find('>') {
                let tag_content = &after_open[..gt];
                let attr_pattern = format!("{}=\"", attr);
                if let Some(attr_start) = tag_content.find(&attr_pattern) {
                    let value_start = attr_start + attr_pattern.len();
                    if let Some(quote_end) = tag_content[value_start..].find('"') {
                        let value = &tag_content[value_start..value_start + quote_end];
                        if !value.is_empty() {
                            return Some(value.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

// ============================================================
// OIDC Logout
// ============================================================

/// OIDC RP-Initiated Logout URL generator.
pub struct OidcLogoutRequest {
    /// End session endpoint URL.
    pub end_session_endpoint: String,

    /// ID token hint.
    pub id_token_hint: Option<String>,

    /// Post-logout redirect URI.
    pub post_logout_redirect_uri: Option<String>,

    /// State parameter.
    pub state: Option<String>,
}

impl OidcLogoutRequest {
    /// Create a new OIDC logout request.
    pub fn new(end_session_endpoint: String) -> Self {
        Self {
            end_session_endpoint,
            id_token_hint: None,
            post_logout_redirect_uri: None,
            state: None,
        }
    }

    /// Set ID token hint.
    pub fn with_id_token_hint(mut self, token: String) -> Self {
        self.id_token_hint = Some(token);
        self
    }

    /// Set post-logout redirect URI.
    pub fn with_redirect_uri(mut self, uri: String) -> Self {
        self.post_logout_redirect_uri = Some(uri);
        self
    }

    /// Set state parameter.
    pub fn with_state(mut self, state: String) -> Self {
        self.state = Some(state);
        self
    }

    /// Generate the logout URL.
    pub fn to_url(&self) -> String {
        let mut params = Vec::new();

        if let Some(ref token) = self.id_token_hint {
            params.push(format!("id_token_hint={}", urlencoding::encode(token)));
        }

        if let Some(ref uri) = self.post_logout_redirect_uri {
            params.push(format!(
                "post_logout_redirect_uri={}",
                urlencoding::encode(uri)
            ));
        }

        if let Some(ref state) = self.state {
            params.push(format!("state={}", urlencoding::encode(state)));
        }

        if params.is_empty() {
            self.end_session_endpoint.clone()
        } else {
            format!("{}?{}", self.end_session_endpoint, params.join("&"))
        }
    }
}

// ============================================================
// Logout Service
// ============================================================

/// Generate logout URL for an identity provider.
pub fn generate_logout_url(
    idp: &IdentityProvider,
    request: &LogoutRequest,
    sp_entity_id: &str,
) -> Result<String, AuthError> {
    match idp.protocol.as_str() {
        s if s == SsoProtocol::Saml.as_str() => {
            let slo_url = idp
                .saml_sso_url
                .as_ref()
                .ok_or_else(|| AuthError::SsoFailed("SAML SLO URL not configured".to_string()))?;

            // For now, use SSO URL as SLO URL (in production, this would be a separate endpoint)
            // IdPs typically have separate SLO endpoints like /slo or /logout
            let slo_endpoint = slo_url.replace("/sso", "/slo");

            let logout_request = SamlLogoutRequest::new(
                sp_entity_id.to_string(),
                slo_endpoint,
                request.subject.clone(),
                idp.saml_nameid_format.clone(),
                request.session_index.clone(),
            );

            logout_request.to_url(request.state.as_deref())
        }
        s if s == SsoProtocol::Oidc.as_str() => {
            let issuer_url = idp.oidc_issuer_url.as_ref().ok_or_else(|| {
                AuthError::SsoFailed("OIDC issuer URL not configured".to_string())
            })?;

            // Standard OIDC end session endpoint (discovered in practice)
            let end_session_endpoint = format!("{}/v1/logout", issuer_url.trim_end_matches('/'));

            let mut logout = OidcLogoutRequest::new(end_session_endpoint);

            if let Some(ref redirect_uri) = request.post_logout_redirect_uri {
                logout = logout.with_redirect_uri(redirect_uri.clone());
            }

            if let Some(ref state) = request.state {
                logout = logout.with_state(state.clone());
            }

            Ok(logout.to_url())
        }
        other => Err(AuthError::SsoFailed(format!(
            "Unsupported SSO protocol for logout: {}",
            other
        ))),
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_saml_logout_request_xml() {
        let request = SamlLogoutRequest::new(
            "https://sp.example.com".to_string(),
            "https://idp.example.com/slo".to_string(),
            "user@example.com".to_string(),
            None,
            Some("session_123".to_string()),
        );

        let xml = request.to_xml();
        assert!(xml.contains("LogoutRequest"));
        assert!(xml.contains("user@example.com"));
        assert!(xml.contains("session_123"));
        assert!(xml.contains("https://sp.example.com"));
    }

    #[test]
    fn test_saml_logout_request_url() {
        let request = SamlLogoutRequest::new(
            "https://sp.example.com".to_string(),
            "https://idp.example.com/slo".to_string(),
            "user@example.com".to_string(),
            None,
            None,
        );

        let url = request.to_url(Some("state123")).unwrap();
        assert!(url.starts_with("https://idp.example.com/slo?SAMLRequest="));
        assert!(url.contains("RelayState=state123"));
    }

    #[test]
    fn test_oidc_logout_request_url() {
        let request = OidcLogoutRequest::new("https://idp.example.com/logout".to_string())
            .with_id_token_hint("eyJ...".to_string())
            .with_redirect_uri("https://app.example.com".to_string())
            .with_state("state123".to_string());

        let url = request.to_url();
        assert!(url.starts_with("https://idp.example.com/logout?"));
        assert!(url.contains("id_token_hint="));
        assert!(url.contains("post_logout_redirect_uri="));
        assert!(url.contains("state=state123"));
    }

    #[test]
    fn test_logout_response() {
        let response = LogoutResponse {
            success: true,
            redirect_url: Some("https://app.example.com".to_string()),
            error: None,
            state: Some("state123".to_string()),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("success"));
        assert!(json.contains("https://app.example.com"));
    }

    #[test]
    fn test_parse_saml_logout_response() {
        // Create a base64 encoded SAML LogoutResponse
        let xml = r#"<?xml version="1.0"?>
<samlp:LogoutResponse xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol"
    ID="resp_123"
    InResponseTo="req_456"
    Version="2.0">
    <saml:Issuer xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion">https://idp.example.com</saml:Issuer>
    <samlp:Status>
        <samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"/>
    </samlp:Status>
</samlp:LogoutResponse>"#;

        let encoded = BASE64.encode(xml.as_bytes());
        let result = parse_saml_logout_response(&encoded, Some("req_456"));
        assert!(result.is_ok());

        let info = result.unwrap();
        assert!(info.success);
        assert_eq!(info.in_response_to, Some("req_456".to_string()));
    }
}
