//! SAML 2.0 provider implementation.
//!
//! Supports enterprise IdPs like:
//! - Microsoft ADFS
//! - Okta (SAML mode)
//! - PingFederate
//! - Shibboleth
//!
//! # SAML Flow
//!
//! 1. SP generates AuthnRequest → redirect to IdP
//! 2. User authenticates at IdP
//! 3. IdP sends SAMLResponse to SP ACS endpoint
//! 4. SP validates signature and extracts assertions

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::{DateTime, Utc};
use orthic_telemetry::{debug_, info_, warn_};

use super::{CallbackParams, SsoAuthResult, SsoProvider, SsoUserInfo};
use crate::error::AuthError;
use crate::types::{IdentityProvider, SsoProtocol};

/// Escape XML special characters to prevent injection attacks.
fn escape_xml(s: &str) -> String {
    let mut output = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            _ => output.push(c),
        }
    }
    output
}

// ============================================================
// SAML Provider
// ============================================================

/// SAML 2.0 provider.
///
/// Handles the SAML authentication flow for enterprise SSO.
pub struct SamlProvider {
    /// Identity provider configuration from database.
    idp: IdentityProvider,

    /// Service Provider (SP) Entity ID.
    sp_entity_id: String,

    /// Assertion Consumer Service (ACS) URL.
    acs_url: String,
}

impl SamlProvider {
    /// Create a new SAML provider.
    ///
    /// # Arguments
    /// * `idp` - Identity provider configuration
    /// * `sp_entity_id` - Service Provider Entity ID
    /// * `acs_url` - Assertion Consumer Service URL
    pub fn new(idp: IdentityProvider, sp_entity_id: String, acs_url: String) -> Self {
        Self {
            idp,
            sp_entity_id,
            acs_url,
        }
    }

    /// Generate SAML AuthnRequest.
    fn generate_authn_request(
        &self,
        logid: &str,
        relay_state: &str,
    ) -> Result<String, AuthError> {
        let issue_instant = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

        let idp_sso_url = self
            .idp
            .saml_sso_url
            .as_ref()
            .ok_or_else(|| AuthError::SsoFailed("SAML SSO URL not configured".to_string()))?;

        // Build AuthnRequest XML with proper escaping to prevent XML injection
        let authn_request = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<samlp:AuthnRequest
    xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol"
    xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion"
    ID="{}"
    Version="2.0"
    IssueInstant="{}"
    Destination="{}"
    AssertionConsumerServiceURL="{}"
    ProtocolBinding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST">
    <saml:Issuer>{}</saml:Issuer>
    <samlp:NameIDPolicy
        Format="{}"
        AllowCreate="true"/>
</samlp:AuthnRequest>"#,
            escape_xml(logid),
            escape_xml(&issue_instant),
            escape_xml(idp_sso_url),
            escape_xml(&self.acs_url),
            escape_xml(&self.sp_entity_id),
            self.get_nameid_format(), // Known safe URN value
        );

        // Deflate and base64 encode for HTTP-Redirect binding
        let compressed = deflate_compress(authn_request.as_bytes())
            .map_err(|e| AuthError::SsoFailed(format!("deflate compression failed: {e}")))?;
        let encoded = BASE64.encode(&compressed);
        let url_encoded = urlencoding::encode(&encoded);

        // Build redirect URL
        let relay_state_param = if !relay_state.is_empty() {
            format!("&RelayState={}", urlencoding::encode(relay_state))
        } else {
            String::new()
        };

        let redirect_url = format!(
            "{}?SAMLRequest={}{}",
            idp_sso_url, url_encoded, relay_state_param
        );

        Ok(redirect_url)
    }

    /// Get NameID format URI.
    fn get_nameid_format(&self) -> &str {
        match self
            .idp
            .saml_nameid_format
            .as_deref()
            .unwrap_or("emailAddress")
        {
            "emailAddress" => "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress",
            "persistent" => "urn:oasis:names:tc:SAML:2.0:nameid-format:persistent",
            "transient" => "urn:oasis:names:tc:SAML:2.0:nameid-format:transient",
            "unspecified" => "urn:oasis:names:tc:SAML:1.1:nameid-format:unspecified",
            _ => "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress",
        }
    }

    /// Parse and validate SAML Response.
    fn parse_saml_response(&self, saml_response_b64: &str) -> Result<SamlAssertion, AuthError> {
        // Decode base64
        let response_xml = BASE64
            .decode(saml_response_b64)
            .map_err(|e| AuthError::SsoFailed(format!("Invalid SAML Response encoding: {}", e)))?;

        let response_str = String::from_utf8(response_xml)
            .map_err(|e| AuthError::SsoFailed(format!("Invalid SAML Response UTF-8: {}", e)))?;

        // Parse XML (simplified - in production use a proper XML parser)
        let assertion = self.extract_assertion(&response_str)?;

        // Validate signature if certificate is configured
        if let Some(ref cert) = self.idp.saml_certificate {
            use super::signature::verify_saml_signature;

            match verify_saml_signature(&response_str, cert) {
                Ok(result) => {
                    debug_!(
                        algorithm = %result.algorithm,
                        subject = ?result.certificate_subject,
                        "SAML signature verified successfully"
                    );
                }
                Err(e) => {
                    let error_msg = e.to_string();
                    // Check if signature is required (default: true for security)
                    if error_msg.contains("No signature found") {
                        if self.idp.saml_require_signed_response.unwrap_or(true) {
                            warn_!(
                                "SAML response has no signature but signature is required"
                            );
                            return Err(AuthError::SsoFailed(
                                "Unsigned SAML response not allowed".to_string(),
                            ));
                        } else {
                            warn_!(
                                "SAML response has no signature - accepting because saml_require_signed_response=false"
                            );
                        }
                    } else {
                        warn_!(error = %e, "SAML signature verification failed");
                        return Err(e);
                    }
                }
            }
        } else {
            // No certificate configured - check if we should require signatures
            if self.idp.saml_require_signed_response.unwrap_or(true) {
                warn_!("No IdP certificate configured but signature is required");
                return Err(AuthError::SsoFailed(
                    "IdP certificate required for signature verification".to_string(),
                ));
            }
            warn_!("No IdP certificate configured - skipping signature verification");
        }

        // Validate conditions
        self.validate_conditions(&assertion)?;

        Ok(assertion)
    }

    /// Extract assertion from SAML Response XML.
    fn extract_assertion(&self, xml: &str) -> Result<SamlAssertion, AuthError> {
        // Simple XML parsing (in production, use quick-xml or similar)
        let subject = extract_xml_value(xml, "NameID")
            .ok_or_else(|| AuthError::SsoFailed("No NameID in SAML Response".to_string()))?;

        let issuer = extract_xml_value(xml, "Issuer");
        let session_index = extract_xml_value(xml, "SessionIndex");

        // Extract attributes
        let email = extract_attribute(xml, "email")
            .or_else(|| {
                extract_attribute(
                    xml,
                    "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress",
                )
            })
            .or_else(|| extract_attribute(xml, "mail"));

        let name = extract_attribute(xml, "displayName")
            .or_else(|| {
                extract_attribute(
                    xml,
                    "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/name",
                )
            })
            .or_else(|| extract_attribute(xml, "cn"));

        let given_name = extract_attribute(xml, "givenName")
            .or_else(|| {
                extract_attribute(
                    xml,
                    "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/givenname",
                )
            })
            .or_else(|| extract_attribute(xml, "firstName"));

        let family_name = extract_attribute(xml, "surname")
            .or_else(|| {
                extract_attribute(
                    xml,
                    "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/surname",
                )
            })
            .or_else(|| extract_attribute(xml, "lastName"));

        let groups = extract_attribute_values(xml, "groups")
            .or_else(|| {
                extract_attribute_values(
                    xml,
                    "http://schemas.microsoft.com/ws/2008/06/identity/claims/groups",
                )
            })
            .unwrap_or_default();

        // Parse timestamps (these are attributes on the Conditions element)
        let not_before = extract_xml_attr(xml, "Conditions", "NotBefore")
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        let not_on_or_after = extract_xml_attr(xml, "Conditions", "NotOnOrAfter")
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        Ok(SamlAssertion {
            subject,
            issuer,
            session_index,
            email,
            name,
            given_name,
            family_name,
            groups,
            not_before,
            not_on_or_after,
            raw_xml: xml.to_string(),
        })
    }

    /// Validate assertion conditions.
    fn validate_conditions(&self, assertion: &SamlAssertion) -> Result<(), AuthError> {
        let now = Utc::now();

        // Check NotBefore
        if let Some(not_before) = assertion.not_before {
            // Allow 5 minute clock skew
            let adjusted = not_before - chrono::Duration::minutes(5);
            if now < adjusted {
                return Err(AuthError::SsoFailed(
                    "SAML Assertion not yet valid".to_string(),
                ));
            }
        }

        // Check NotOnOrAfter
        if let Some(not_on_or_after) = assertion.not_on_or_after {
            // Allow 5 minute clock skew
            let adjusted = not_on_or_after + chrono::Duration::minutes(5);
            if now >= adjusted {
                return Err(AuthError::SsoFailed(
                    "SAML Assertion has expired".to_string(),
                ));
            }
        }

        // Validate issuer matches expected IdP
        if let (Some(ref issuer), Some(ref expected)) =
            (&assertion.issuer, &self.idp.saml_entity_id)
        {
            if issuer != expected {
                return Err(AuthError::SsoFailed(format!(
                    "SAML Issuer mismatch: expected {}, got {}",
                    expected, issuer
                )));
            }
        }

        Ok(())
    }

    /// Convert SAML assertion to SsoUserInfo.
    fn assertion_to_user_info(&self, assertion: &SamlAssertion) -> SsoUserInfo {
        SsoUserInfo {
            subject: assertion.subject.clone(),
            email: assertion.email.clone(),
            email_verified: Some(true), // SAML assertions are trusted
            name: assertion.name.clone(),
            given_name: assertion.given_name.clone(),
            family_name: assertion.family_name.clone(),
            picture: None, // SAML typically doesn't include pictures
            groups: assertion.groups.clone(),
            raw_claims: serde_json::json!({
                "subject": assertion.subject,
                "email": assertion.email,
                "name": assertion.name,
                "given_name": assertion.given_name,
                "family_name": assertion.family_name,
                "groups": assertion.groups,
                "issuer": assertion.issuer,
                "session_index": assertion.session_index,
            }),
        }
    }
}

#[async_trait]
impl SsoProvider for SamlProvider {
    fn protocol(&self) -> SsoProtocol {
        SsoProtocol::Saml
    }

    fn idp(&self) -> &IdentityProvider {
        &self.idp
    }

    async fn login_url(&self, state: &str, _redirect_uri: &str) -> Result<String, AuthError> {
        debug_!(idp_id = %self.idp.id, "Generating SAML login URL");
        // Generate unique request ID
        let logid = format!(
            "_{}_{}",
            generate_logid(),
            Utc::now().timestamp_millis()
        );

        // State is used as RelayState in SAML
        let url = self.generate_authn_request(&logid, state)?;
        info_!(idp_id = %self.idp.id, logid = %logid, "SAML AuthnRequest generated");
        Ok(url)
    }

    async fn authenticate(
        &self,
        callback_params: &CallbackParams,
    ) -> Result<SsoAuthResult, AuthError> {
        debug_!(idp_id = %self.idp.id, "Processing SAML authentication callback");

        // Get SAML Response
        let saml_response = callback_params
            .saml_response
            .as_ref()
            .ok_or_else(|| {
                warn_!(idp_id = %self.idp.id, "No SAML Response in callback");
                AuthError::SsoFailed("No SAML Response in callback".to_string())
            })?;

        // Parse and validate
        let assertion = self.parse_saml_response(saml_response)?;

        // Convert to user info
        let user_info = self.assertion_to_user_info(&assertion);

        info_!(idp_id = %self.idp.id, subject = %user_info.subject, email = ?user_info.email, "SAML authentication completed");
        Ok(SsoAuthResult {
            user_info,
            id_token: None, // SAML doesn't use ID tokens
            access_token: None,
            refresh_token: None,
        })
    }
}

// ============================================================
// SAML Assertion
// ============================================================

/// Parsed SAML Assertion.
#[derive(Debug, Clone)]
pub struct SamlAssertion {
    /// Subject (NameID value).
    pub subject: String,

    /// Issuer (IdP Entity ID).
    pub issuer: Option<String>,

    /// Session index for SLO.
    pub session_index: Option<String>,

    /// User's email.
    pub email: Option<String>,

    /// Display name.
    pub name: Option<String>,

    /// Given name.
    pub given_name: Option<String>,

    /// Family name.
    pub family_name: Option<String>,

    /// Group memberships.
    pub groups: Vec<String>,

    /// Condition: NotBefore.
    pub not_before: Option<DateTime<Utc>>,

    /// Condition: NotOnOrAfter.
    pub not_on_or_after: Option<DateTime<Utc>>,

    /// Raw XML for debugging.
    pub raw_xml: String,
}

// ============================================================
// Helper Functions
// ============================================================

/// Simple DEFLATE compression (for HTTP-Redirect binding).
fn deflate_compress(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    use std::io::Write;
    let mut encoder =
        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data)?;
    encoder.finish()
}

/// Generate a random request ID.
///
/// Uses `OsRng` for cryptographically secure random number generation.
fn generate_logid() -> String {
    use rand::rngs::OsRng;
    use rand::Rng;
    (0..32)
        .map(|_| {
            let idx = OsRng.gen_range(0..16);
            char::from_digit(idx, 16).unwrap_or('0')
        })
        .collect()
}

/// Extract a simple XML element value (not production-ready).
fn extract_xml_value(xml: &str, tag: &str) -> Option<String> {
    // Try with namespace prefix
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

/// Extract an XML element's attribute value.
fn extract_xml_attr(xml: &str, element: &str, attr: &str) -> Option<String> {
    // Try with namespace prefix
    for prefix in &["saml:", "samlp:", ""] {
        let open_tag = format!("<{}{}", prefix, element);
        if let Some(start) = xml.find(&open_tag) {
            let after_open = &xml[start..];
            // Find the closing > of this element
            if let Some(gt) = after_open.find('>') {
                let tag_content = &after_open[..gt];
                // Look for the attribute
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

/// Extract a SAML attribute value.
fn extract_attribute(xml: &str, name: &str) -> Option<String> {
    // Look for Attribute with matching Name
    let pattern = format!("Name=\"{}\"", name);
    if let Some(attr_start) = xml.find(&pattern) {
        // Find the AttributeValue
        let after_attr = &xml[attr_start..];
        if let Some(value_start) = after_attr.find("<saml:AttributeValue") {
            let value_section = &after_attr[value_start..];
            if let Some(gt) = value_section.find('>') {
                let content_start = gt + 1;
                if let Some(end) = value_section[content_start..].find("</saml:AttributeValue>") {
                    let value = value_section[content_start..content_start + end].trim();
                    if !value.is_empty() {
                        return Some(value.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Extract multiple SAML attribute values (for groups).
fn extract_attribute_values(xml: &str, name: &str) -> Option<Vec<String>> {
    let pattern = format!("Name=\"{}\"", name);
    if let Some(attr_start) = xml.find(&pattern) {
        let mut values = Vec::new();
        let after_attr = &xml[attr_start..];

        // Find all AttributeValue elements until next Attribute or end
        let mut search_pos = 0;
        while let Some(value_start) = after_attr[search_pos..].find("<saml:AttributeValue") {
            let abs_start = search_pos + value_start;
            let value_section = &after_attr[abs_start..];

            if let Some(gt) = value_section.find('>') {
                let content_start = gt + 1;
                if let Some(end) = value_section[content_start..].find("</saml:AttributeValue>") {
                    let value = value_section[content_start..content_start + end].trim();
                    if !value.is_empty() {
                        values.push(value.to_string());
                    }
                    search_pos = abs_start + content_start + end;
                } else {
                    break;
                }
            } else {
                break;
            }

            // Check if we've reached a new Attribute element
            if after_attr[search_pos..].starts_with("<saml:Attribute ") {
                break;
            }
        }

        if !values.is_empty() {
            return Some(values);
        }
    }
    None
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::IdpStatus;

    fn create_test_idp() -> IdentityProvider {
        let now = chrono::Utc::now();
        IdentityProvider {
            id: "idp_saml_test".to_string(),
            organization_id: "org_test".to_string(),
            name: "Test SAML IdP".to_string(),
            protocol: SsoProtocol::Saml.as_str().to_string(),
            status: IdpStatus::Active.as_str().to_string(),
            nonce: None,
            oidc_issuer_url: None,
            oidc_client_id: None,
            oidc_client_secret: None,
            oidc_client_secret_encrypted: None,
            oidc_client_secret_nonce: None,
            oidc_scopes: Some(vec![]),
            saml_entity_id: Some("https://idp.example.com".to_string()),
            saml_sso_url: Some("https://idp.example.com/sso".to_string()),
            saml_slo_url: None,
            saml_certificate: Some("MIIC...".to_string()),
            saml_nameid_format: Some("emailAddress".to_string()),
            saml_sign_requests: Some(false),
            saml_require_signed_response: Some(false), // Disable for tests
            auto_provision_users: Some(true),
            default_role_id: None,
            email_domains: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn test_saml_provider_creation() {
        let idp = create_test_idp();
        let provider = SamlProvider::new(
            idp.clone(),
            "https://sp.example.com".to_string(),
            "https://sp.example.com/auth/saml/acs".to_string(),
        );

        assert_eq!(provider.protocol(), SsoProtocol::Saml);
        assert_eq!(provider.idp().id, "idp_saml_test");
    }

    #[test]
    fn test_nameid_format() {
        let idp = create_test_idp();
        let provider = SamlProvider::new(
            idp,
            "https://sp.example.com".to_string(),
            "https://sp.example.com/auth/saml/acs".to_string(),
        );

        assert_eq!(
            provider.get_nameid_format(),
            "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress"
        );
    }

    #[test]
    fn test_generate_logid() {
        let id1 = generate_logid();
        let id2 = generate_logid();

        assert_eq!(id1.len(), 32);
        assert_eq!(id2.len(), 32);
        assert_ne!(id1, id2);
        assert!(id1.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_extract_xml_value() {
        let xml = r#"<saml:Issuer>https://idp.example.com</saml:Issuer>"#;
        assert_eq!(
            extract_xml_value(xml, "Issuer"),
            Some("https://idp.example.com".to_string())
        );
    }

    #[test]
    fn test_extract_xml_value_with_nameid() {
        let xml = r#"<saml:NameID Format="urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress">user@example.com</saml:NameID>"#;
        assert_eq!(
            extract_xml_value(xml, "NameID"),
            Some("user@example.com".to_string())
        );
    }

    #[test]
    fn test_extract_attribute() {
        let xml = r#"
        <saml:Attribute Name="email">
            <saml:AttributeValue>user@example.com</saml:AttributeValue>
        </saml:Attribute>
        "#;
        assert_eq!(
            extract_attribute(xml, "email"),
            Some("user@example.com".to_string())
        );
    }

    #[test]
    fn test_saml_assertion_to_user_info() {
        let idp = create_test_idp();
        let provider = SamlProvider::new(
            idp,
            "https://sp.example.com".to_string(),
            "https://sp.example.com/auth/saml/acs".to_string(),
        );

        let assertion = SamlAssertion {
            subject: "user@example.com".to_string(),
            issuer: Some("https://idp.example.com".to_string()),
            session_index: Some("_session123".to_string()),
            email: Some("user@example.com".to_string()),
            name: Some("Test User".to_string()),
            given_name: Some("Test".to_string()),
            family_name: Some("User".to_string()),
            groups: vec!["admins".to_string(), "users".to_string()],
            not_before: None,
            not_on_or_after: None,
            raw_xml: String::new(),
        };

        let user_info = provider.assertion_to_user_info(&assertion);

        assert_eq!(user_info.subject, "user@example.com");
        assert_eq!(user_info.email, Some("user@example.com".to_string()));
        assert_eq!(user_info.name, Some("Test User".to_string()));
        assert_eq!(user_info.groups.len(), 2);
        assert_eq!(user_info.email_verified, Some(true));
    }

    #[test]
    fn test_validate_conditions_valid() {
        let idp = create_test_idp();
        let provider = SamlProvider::new(
            idp,
            "https://sp.example.com".to_string(),
            "https://sp.example.com/auth/saml/acs".to_string(),
        );

        let now = Utc::now();
        let assertion = SamlAssertion {
            subject: "user@example.com".to_string(),
            issuer: Some("https://idp.example.com".to_string()),
            session_index: None,
            email: None,
            name: None,
            given_name: None,
            family_name: None,
            groups: vec![],
            not_before: Some(now - chrono::Duration::minutes(5)),
            not_on_or_after: Some(now + chrono::Duration::minutes(5)),
            raw_xml: String::new(),
        };

        assert!(provider.validate_conditions(&assertion).is_ok());
    }

    #[test]
    fn test_validate_conditions_expired() {
        let idp = create_test_idp();
        let provider = SamlProvider::new(
            idp,
            "https://sp.example.com".to_string(),
            "https://sp.example.com/auth/saml/acs".to_string(),
        );

        let now = Utc::now();
        let assertion = SamlAssertion {
            subject: "user@example.com".to_string(),
            issuer: Some("https://idp.example.com".to_string()),
            session_index: None,
            email: None,
            name: None,
            given_name: None,
            family_name: None,
            groups: vec![],
            not_before: Some(now - chrono::Duration::hours(2)),
            not_on_or_after: Some(now - chrono::Duration::hours(1)),
            raw_xml: String::new(),
        };

        let result = provider.validate_conditions(&assertion);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("expired"));
    }

    #[test]
    fn test_validate_conditions_not_yet_valid() {
        let idp = create_test_idp();
        let provider = SamlProvider::new(
            idp,
            "https://sp.example.com".to_string(),
            "https://sp.example.com/auth/saml/acs".to_string(),
        );

        let now = Utc::now();
        let assertion = SamlAssertion {
            subject: "user@example.com".to_string(),
            issuer: Some("https://idp.example.com".to_string()),
            session_index: None,
            email: None,
            name: None,
            given_name: None,
            family_name: None,
            groups: vec![],
            not_before: Some(now + chrono::Duration::hours(1)),
            not_on_or_after: Some(now + chrono::Duration::hours(2)),
            raw_xml: String::new(),
        };

        let result = provider.validate_conditions(&assertion);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not yet valid"));
    }

    #[test]
    fn test_deflate_compress() {
        let data = b"<saml:AuthnRequest>...</saml:AuthnRequest>";
        let compressed = deflate_compress(data).unwrap();

        // Compressed data should be non-empty and smaller or similar size
        assert!(!compressed.is_empty());
    }
}
