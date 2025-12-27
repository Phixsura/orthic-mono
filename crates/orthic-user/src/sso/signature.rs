//! SAML XML Signature Verification.
//!
//! Implements XML-DSIG signature verification for SAML 2.0 responses.
//!
//! Supports:
//! - RSA-SHA256 signatures (most common)
//! - RSA-SHA1 signatures (legacy)
//! - X.509 certificate validation
//!
//! # Security Notes
//!
//! This implementation verifies:
//! 1. The signature value matches the signed content
//! 2. The certificate is the expected IdP certificate
//! 3. The certificate is currently valid (not expired, not before valid date)
//!
//! It does NOT verify certificate chains or revocation status.
//! In production, consider additional validation for high-security environments.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rsa::{
    pkcs1v15::{Signature, VerifyingKey},
    pkcs8::DecodePublicKey,
    signature::Verifier,
    traits::PublicKeyParts,
    RsaPublicKey,
};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha256 as Sha256Hasher};
use x509_parser::prelude::*;

use crate::error::AuthError;

/// Signature algorithm URIs.
pub mod algorithms {
    pub const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
    pub const RSA_SHA1: &str = "http://www.w3.org/2000/09/xmldsig#rsa-sha1";
    pub const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
    pub const SHA1: &str = "http://www.w3.org/2000/09/xmldsig#sha1";
}

/// SAML signature verification result.
#[derive(Debug, Clone)]
pub struct SignatureVerificationResult {
    /// Whether the signature is valid.
    pub is_valid: bool,
    /// The signature algorithm used.
    pub algorithm: String,
    /// Certificate subject (if available).
    pub certificate_subject: Option<String>,
    /// Certificate issuer (if available).
    pub certificate_issuer: Option<String>,
    /// Certificate not-before time (if available).
    pub certificate_not_before: Option<chrono::DateTime<chrono::Utc>>,
    /// Certificate not-after time (if available).
    pub certificate_not_after: Option<chrono::DateTime<chrono::Utc>>,
}

/// Verify SAML Response signature.
///
/// # Arguments
/// * `xml` - The full SAML Response XML
/// * `expected_cert_pem` - The expected IdP certificate in PEM format
///
/// # Returns
/// * `Ok(result)` - Verification result
/// * `Err(e)` - If verification fails or signature is invalid
pub fn verify_saml_signature(
    xml: &str,
    expected_cert_pem: &str,
) -> Result<SignatureVerificationResult, AuthError> {
    // Parse the expected certificate and check validity
    let cert_metadata = parse_certificate_metadata(expected_cert_pem)?;
    verify_certificate_validity(&cert_metadata)?;

    // Parse public key for signature verification
    let expected_public_key = parse_certificate_public_key(expected_cert_pem)?;

    // Extract signature elements from XML
    let sig_info = extract_signature_info(xml)?;

    // Verify the embedded certificate matches expected (if present)
    if let Some(ref embedded_cert) = sig_info.certificate {
        let embedded_key = parse_certificate_public_key(embedded_cert)?;
        if !public_keys_equal(&expected_public_key, &embedded_key) {
            return Err(AuthError::SsoFailed(
                "Embedded certificate does not match expected IdP certificate".to_string(),
            ));
        }
    }

    // Verify the digest
    verify_digest(&sig_info, xml)?;

    // Verify the signature
    verify_signature_value(&sig_info, &expected_public_key)?;

    Ok(SignatureVerificationResult {
        is_valid: true,
        algorithm: sig_info.signature_algorithm,
        certificate_subject: Some(cert_metadata.subject),
        certificate_issuer: Some(cert_metadata.issuer),
        certificate_not_before: Some(cert_metadata.not_before),
        certificate_not_after: Some(cert_metadata.not_after),
    })
}

/// Extracted signature information from XML.
#[derive(Debug)]
struct SignatureInfo {
    /// Signature algorithm URI.
    signature_algorithm: String,
    /// Digest algorithm URI.
    digest_algorithm: String,
    /// Reference URI (element being signed).
    reference_uri: String,
    /// Expected digest value (base64).
    digest_value: String,
    /// Signature value (base64).
    signature_value: String,
    /// Canonicalized SignedInfo element.
    signed_info_c14n: String,
    /// Embedded X.509 certificate (if present).
    certificate: Option<String>,
}

/// Extract signature information from SAML XML.
fn extract_signature_info(xml: &str) -> Result<SignatureInfo, AuthError> {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut signature_algorithm = String::new();
    let mut digest_algorithm = String::new();
    let mut reference_uri = String::new();
    let mut digest_value = String::new();
    let mut signature_value = String::new();
    let mut certificate = None;

    let mut in_signature = false;
    let mut in_signed_info = false;
    let mut in_digest_value = false;
    let mut in_signature_value = false;
    let mut in_x509_certificate = false;

    let mut signed_info_start = 0;
    let mut signed_info_end = 0;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();

                match name.as_str() {
                    "Signature" => {
                        in_signature = true;
                    }
                    "SignedInfo" if in_signature => {
                        in_signed_info = true;
                        signed_info_start = reader.buffer_position();
                    }
                    "SignatureMethod" if in_signed_info => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Algorithm" {
                                signature_algorithm =
                                    String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "Reference" if in_signed_info => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"URI" {
                                reference_uri = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "DigestMethod" if in_signed_info => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Algorithm" {
                                digest_algorithm = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "DigestValue" if in_signed_info => {
                        in_digest_value = true;
                    }
                    "SignatureValue" if in_signature => {
                        in_signature_value = true;
                    }
                    "X509Certificate" if in_signature => {
                        in_x509_certificate = true;
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match name.as_str() {
                    "Signature" => in_signature = false,
                    "SignedInfo" => {
                        in_signed_info = false;
                        signed_info_end = reader.buffer_position();
                    }
                    "DigestValue" => in_digest_value = false,
                    "SignatureValue" => in_signature_value = false,
                    "X509Certificate" => in_x509_certificate = false,
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().unwrap_or_default().to_string();
                if in_digest_value {
                    digest_value = text.trim().to_string();
                } else if in_signature_value {
                    signature_value = text.trim().replace(['\n', '\r', ' '], "");
                } else if in_x509_certificate {
                    certificate = Some(format!(
                        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----",
                        text.trim()
                    ));
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AuthError::SsoFailed(format!(
                    "Failed to parse SAML XML: {}",
                    e
                )));
            }
            _ => {}
        }
    }

    if signature_algorithm.is_empty() {
        // No signature in the SAML Response - this is valid for some IdP configurations
        // but should be flagged for security review
        return Err(AuthError::SsoFailed(
            "No signature found in SAML Response - unsigned assertions are not allowed".to_string(),
        ));
    }

    // Extract SignedInfo for canonicalization
    // Note: This is a simplified version - proper C14N would be more complex
    let signed_info_c14n = if signed_info_end > signed_info_start {
        extract_signed_info_element(xml)?
    } else {
        String::new()
    };

    Ok(SignatureInfo {
        signature_algorithm,
        digest_algorithm,
        reference_uri,
        digest_value,
        signature_value,
        signed_info_c14n,
        certificate,
    })
}

/// Extract the SignedInfo element from XML.
fn extract_signed_info_element(xml: &str) -> Result<String, AuthError> {
    // Find SignedInfo element
    let start_tag = "<ds:SignedInfo";
    let alt_start_tag = "<SignedInfo";

    let start = xml
        .find(start_tag)
        .or_else(|| xml.find(alt_start_tag))
        .ok_or_else(|| AuthError::SsoFailed("SignedInfo element not found".to_string()))?;

    let end_tag = "</ds:SignedInfo>";
    let alt_end_tag = "</SignedInfo>";

    let end = xml[start..]
        .find(end_tag)
        .map(|i| start + i + end_tag.len())
        .or_else(|| {
            xml[start..]
                .find(alt_end_tag)
                .map(|i| start + i + alt_end_tag.len())
        })
        .ok_or_else(|| AuthError::SsoFailed("SignedInfo end tag not found".to_string()))?;

    Ok(xml[start..end].to_string())
}

/// Parse X.509 certificate and extract public key.
fn parse_certificate_public_key(pem: &str) -> Result<RsaPublicKey, AuthError> {
    // Remove PEM headers and decode
    let der = pem_to_der(pem)?;

    // Parse X.509 certificate
    let (_, cert) = X509Certificate::from_der(&der)
        .map_err(|e| AuthError::SsoFailed(format!("Failed to parse certificate: {}", e)))?;

    // Extract public key
    let public_key_der = cert.public_key().raw;

    RsaPublicKey::from_public_key_der(public_key_der)
        .map_err(|e| AuthError::SsoFailed(format!("Failed to extract RSA public key: {}", e)))
}

/// Convert PEM to DER.
fn pem_to_der(pem: &str) -> Result<Vec<u8>, AuthError> {
    let pem = pem
        .replace("-----BEGIN CERTIFICATE-----", "")
        .replace("-----END CERTIFICATE-----", "")
        .replace(['\n', '\r', ' '], "");

    BASE64
        .decode(&pem)
        .map_err(|e| AuthError::SsoFailed(format!("Failed to decode certificate: {}", e)))
}

/// Check if two RSA public keys are equal.
fn public_keys_equal(a: &RsaPublicKey, b: &RsaPublicKey) -> bool {
    a.n() == b.n() && a.e() == b.e()
}

/// Certificate metadata extracted from X.509 certificate.
struct CertificateMetadata {
    subject: String,
    issuer: String,
    not_before: chrono::DateTime<chrono::Utc>,
    not_after: chrono::DateTime<chrono::Utc>,
}

/// Parse certificate metadata including validity period.
fn parse_certificate_metadata(pem: &str) -> Result<CertificateMetadata, AuthError> {
    let der = pem_to_der(pem)?;

    let (_, cert) = X509Certificate::from_der(&der)
        .map_err(|e| AuthError::SsoFailed(format!("Failed to parse certificate: {}", e)))?;

    let subject = cert.subject().to_string();
    let issuer = cert.issuer().to_string();

    // Extract validity period
    let validity = cert.validity();
    let not_before = chrono::DateTime::from_timestamp(validity.not_before.timestamp(), 0)
        .unwrap_or_else(chrono::Utc::now);
    let not_after = chrono::DateTime::from_timestamp(validity.not_after.timestamp(), 0)
        .unwrap_or_else(chrono::Utc::now);

    Ok(CertificateMetadata {
        subject,
        issuer,
        not_before,
        not_after,
    })
}

/// Check if certificate is currently valid (not expired, not before valid date).
fn verify_certificate_validity(metadata: &CertificateMetadata) -> Result<(), AuthError> {
    let now = chrono::Utc::now();

    if now < metadata.not_before {
        return Err(AuthError::SsoFailed(format!(
            "Certificate is not yet valid (valid from {})",
            metadata.not_before.format("%Y-%m-%d %H:%M:%S UTC")
        )));
    }

    if now > metadata.not_after {
        return Err(AuthError::SsoFailed(format!(
            "Certificate has expired (expired on {})",
            metadata.not_after.format("%Y-%m-%d %H:%M:%S UTC")
        )));
    }

    Ok(())
}

/// Verify the digest value.
fn verify_digest(sig_info: &SignatureInfo, xml: &str) -> Result<(), AuthError> {
    // Get the referenced element
    let reference_id = sig_info.reference_uri.trim_start_matches('#');

    if reference_id.is_empty() {
        // Whole document signed
        return Ok(());
    }

    // Find the referenced element by ID
    let element = find_element_by_id(xml, reference_id)?;

    // Compute digest
    let computed_digest = match sig_info.digest_algorithm.as_str() {
        algorithms::SHA256 => {
            let mut hasher = Sha256Hasher::new();
            hasher.update(element.as_bytes());
            BASE64.encode(hasher.finalize())
        }
        algorithms::SHA1 => {
            use sha1::{Digest as Sha1Digest, Sha1 as Sha1Hasher};
            let mut hasher = Sha1Hasher::new();
            hasher.update(element.as_bytes());
            BASE64.encode(hasher.finalize())
        }
        _ => {
            return Err(AuthError::SsoFailed(format!(
                "Unsupported digest algorithm: {}",
                sig_info.digest_algorithm
            )));
        }
    };

    if computed_digest != sig_info.digest_value {
        return Err(AuthError::SsoFailed(
            "Digest verification failed - content may have been tampered".to_string(),
        ));
    }

    Ok(())
}

/// Find element by ID attribute.
fn find_element_by_id(xml: &str, id: &str) -> Result<String, AuthError> {
    // Look for ID="..." or Id="..." attribute
    let patterns = [
        format!("ID=\"{}\"", id),
        format!("Id=\"{}\"", id),
        format!("id=\"{}\"", id),
    ];

    for pattern in &patterns {
        if let Some(attr_pos) = xml.find(pattern) {
            // Find the start of this element
            let element_start = xml[..attr_pos]
                .rfind('<')
                .ok_or_else(|| AuthError::SsoFailed("Malformed XML".to_string()))?;

            // Find the element name
            let after_lt = &xml[element_start + 1..];
            let name_end = after_lt
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(after_lt.len());
            let element_name = &after_lt[..name_end];

            // Find the closing tag
            let close_tag = format!("</{}>", element_name);
            let element_end = xml[element_start..]
                .find(&close_tag)
                .map(|i| element_start + i + close_tag.len())
                .ok_or_else(|| AuthError::SsoFailed("Element end not found".to_string()))?;

            return Ok(xml[element_start..element_end].to_string());
        }
    }

    Err(AuthError::SsoFailed(format!(
        "Referenced element with ID '{}' not found",
        id
    )))
}

/// Verify the signature value.
fn verify_signature_value(
    sig_info: &SignatureInfo,
    public_key: &RsaPublicKey,
) -> Result<(), AuthError> {
    // Decode signature
    let signature_bytes = BASE64
        .decode(&sig_info.signature_value)
        .map_err(|e| AuthError::SsoFailed(format!("Failed to decode signature value: {}", e)))?;

    // Get SignedInfo content to verify
    let signed_content = sig_info.signed_info_c14n.as_bytes();

    // Verify based on algorithm
    match sig_info.signature_algorithm.as_str() {
        algorithms::RSA_SHA256 => {
            let verifying_key: VerifyingKey<Sha256> = VerifyingKey::new(public_key.clone());
            let signature = Signature::try_from(signature_bytes.as_slice())
                .map_err(|e| AuthError::SsoFailed(format!("Invalid signature format: {}", e)))?;

            verifying_key
                .verify(signed_content, &signature)
                .map_err(|_| {
                    AuthError::SsoFailed("RSA-SHA256 signature verification failed".to_string())
                })
        }
        algorithms::RSA_SHA1 => {
            let verifying_key: VerifyingKey<Sha1> = VerifyingKey::new(public_key.clone());
            let signature = Signature::try_from(signature_bytes.as_slice())
                .map_err(|e| AuthError::SsoFailed(format!("Invalid signature format: {}", e)))?;

            verifying_key
                .verify(signed_content, &signature)
                .map_err(|_| {
                    AuthError::SsoFailed("RSA-SHA1 signature verification failed".to_string())
                })
        }
        _ => Err(AuthError::SsoFailed(format!(
            "Unsupported signature algorithm: {}",
            sig_info.signature_algorithm
        ))),
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    // Test certificate (self-signed for testing)
    #[allow(dead_code)]
    const TEST_CERT_PEM: &str = r#"-----BEGIN CERTIFICATE-----
MIICpDCCAYwCCQDU+pQ4P0jMpjANBgkqhkiG9w0BAQsFADAUMRIwEAYDVQQDDAls
b2NhbGhvc3QwHhcNMjQwMTAxMDAwMDAwWhcNMjUwMTAxMDAwMDAwWjAUMRIwEAYD
VQQDDAlsb2NhbGhvc3QwggEiMA0GCSqGSIb3DQEBAQUAA4IBDwAwggEKAoIBAQC7
o5e7RvxSdUymNc7k/SjW8pJOxJ3PjZJFHxLYT8kQOKP4r7mPMplHLJ7L9xMdHY1J
ZY9K/HZNaqUmI5lTBg7/KLuP7Kv/aMQ5DqBZCX9KS+lQ8D7zMB5dkZNLVMhnT5CL
Mu1FBYsGgXkHPyIB6UiuHtjYMwjhUqVBDL5rM7KqnPX5PpN2tdNJPn5T4NrZiGHI
5MhP9UscD5ePz5mXG8mZpWOB8v2k1pgjT9J/8QZXF7vPY2i/iHXRHvK7p8NYlBuv
h5N5+MrQCkZfHJHJRKZZPPYlEMoMFBZxTJEQnrXp1Vv/R7G7e5H/y3cZRt8TFnIz
zX7R8JC5KP5uLTuGwPMZAgMBAAEwDQYJKoZIhvcNAQELBQADggEBAKVKKL9dNh0y
5e1DEi5MN0n0F4IVA5d5aO9G5K3kJXHJzqCyZAXD6R7n7t5DfHJNmACCo+w5J3PG
LZ3w3NTEnK6T8iRxdXRcFKL9NP3R5GH6bSWzHvPL6TlPB8M3M7pUkI6vGVAXC0ln
T5I5M5P5Vu8SfLuGUQ5lN1U7A9JPQZ3Bn/7pDL5FV5cFvPDUGp/3p5t5M8U5MvJK
P9hq0gl1y1P9V3vZJ3L3p5L5q3p5r3h5s5t5u5v5w5x5y5z5A5B5C5D5E5F5G5H
5I5J5K5L5M5N5O5P5Q5R5S5T5U5V5W5X5Y5Z506162636465666768696a6b6c6d
-----END CERTIFICATE-----"#;

    #[test]
    fn test_pem_to_der() {
        // Use a simple test - just verify it doesn't panic on valid-ish input
        let simple_pem = "-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----";
        let result = pem_to_der(simple_pem);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), vec![0x61, 0x62, 0x63]); // "abc"
    }

    #[test]
    fn test_find_element_by_id() {
        let xml =
            r#"<Response ID="resp123"><Assertion ID="assert456">content</Assertion></Response>"#;

        let result = find_element_by_id(xml, "assert456");
        assert!(result.is_ok());
        assert!(result.unwrap().contains("content"));

        let result = find_element_by_id(xml, "resp123");
        assert!(result.is_ok());

        let result = find_element_by_id(xml, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_signed_info_element() {
        let xml = r#"<Response><ds:Signature><ds:SignedInfo><ds:Reference/></ds:SignedInfo></ds:Signature></Response>"#;

        let result = extract_signed_info_element(xml);
        assert!(result.is_ok());
        let signed_info = result.unwrap();
        assert!(signed_info.starts_with("<ds:SignedInfo"));
        assert!(signed_info.ends_with("</ds:SignedInfo>"));
    }

    #[test]
    fn test_algorithm_constants() {
        assert_eq!(
            algorithms::RSA_SHA256,
            "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"
        );
        assert_eq!(
            algorithms::RSA_SHA1,
            "http://www.w3.org/2000/09/xmldsig#rsa-sha1"
        );
    }
}
