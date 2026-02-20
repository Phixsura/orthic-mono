//! URL validation utilities for SSRF prevention.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

/// Validates that a URL is safe for outbound requests (prevents SSRF).
///
/// # Security
/// This function blocks:
/// - Non-HTTP(S) schemes (file://, gopher://, etc.)
/// - Private IP addresses (10.x, 172.16-31.x, 192.168.x)
/// - Loopback addresses (127.x, ::1)
/// - Link-local addresses (169.254.x, fe80::)
/// - Cloud metadata endpoints (169.254.169.254)
/// - Internal hostnames (.local, .internal)
///
/// # Returns
/// `Ok(())` if the URL is safe, `Err(String)` with reason if blocked.
pub fn validate_external_url(url_str: &str) -> Result<(), String> {
    let url = Url::parse(url_str).map_err(|e| format!("invalid URL: {}", e))?;

    // Only allow http/https
    match url.scheme() {
        "http" | "https" => {}
        scheme => return Err(format!("disallowed scheme: {}", scheme)),
    }

    // Must have a host
    let host = url.host_str().ok_or("missing host")?;

    // Check if host is an IP address
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_private_ip(&ip) {
            return Err(format!("private IP not allowed: {}", ip));
        }
    }

    // Block localhost variants
    let host_lower = host.to_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower == "127.0.0.1"
        || host_lower == "::1"
        || host_lower == "[::1]"
    {
        return Err("localhost not allowed".to_string());
    }

    // Block metadata endpoints and internal hostnames
    if host_lower == "169.254.169.254"
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".localdomain")
    {
        return Err("internal hostname not allowed".to_string());
    }

    // Block common cloud metadata endpoints
    if host_lower == "metadata.google.internal"
        || host_lower == "metadata"
        || host_lower.starts_with("metadata.")
    {
        return Err("cloud metadata endpoint not allowed".to_string());
    }

    Ok(())
}

/// Check if an IP address is private/internal.
fn is_private_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => is_private_ipv4(ipv4),
        IpAddr::V6(ipv6) => is_private_ipv6(ipv6),
    }
}

fn is_private_ipv4(ip: &Ipv4Addr) -> bool {
    ip.is_private()           // 10.x, 172.16-31.x, 192.168.x
        || ip.is_loopback()   // 127.x
        || ip.is_link_local() // 169.254.x
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || is_cgnat(ip)       // 100.64-127.x (Carrier-Grade NAT)
}

fn is_private_ipv6(ip: &Ipv6Addr) -> bool {
    ip.is_loopback()       // ::1
        || ip.is_unspecified()  // ::
        || is_ula(ip)          // fc00::/7 (Unique Local Address)
        || is_link_local_ipv6(ip) // fe80::/10
}

/// Check if IPv4 is in CGNAT range (100.64.0.0/10)
fn is_cgnat(ip: &Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 100 && (64..=127).contains(&octets[1])
}

/// Check if IPv6 is ULA (fc00::/7)
fn is_ula(ip: &Ipv6Addr) -> bool {
    let segments = ip.segments();
    (segments[0] & 0xfe00) == 0xfc00
}

/// Check if IPv6 is link-local (fe80::/10)
fn is_link_local_ipv6(ip: &Ipv6Addr) -> bool {
    let segments = ip.segments();
    (segments[0] & 0xffc0) == 0xfe80
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_external_urls() {
        assert!(validate_external_url("https://api.example.com/webhook").is_ok());
        assert!(validate_external_url("http://webhook.acme.io:8080/callback").is_ok());
        assert!(validate_external_url("https://8.8.8.8/api").is_ok());
    }

    #[test]
    fn test_blocked_schemes() {
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("gopher://evil.com").is_err());
        assert!(validate_external_url("ftp://ftp.example.com").is_err());
    }

    #[test]
    fn test_blocked_localhost() {
        assert!(validate_external_url("http://localhost/api").is_err());
        assert!(validate_external_url("http://127.0.0.1/api").is_err());
        assert!(validate_external_url("http://[::1]/api").is_err());
        assert!(validate_external_url("http://test.localhost/api").is_err());
    }

    #[test]
    fn test_blocked_private_ips() {
        // 10.x.x.x
        assert!(validate_external_url("http://10.0.0.1/api").is_err());
        // 172.16-31.x.x
        assert!(validate_external_url("http://172.16.0.1/api").is_err());
        assert!(validate_external_url("http://172.31.255.255/api").is_err());
        // 192.168.x.x
        assert!(validate_external_url("http://192.168.1.1/api").is_err());
        // CGNAT
        assert!(validate_external_url("http://100.64.0.1/api").is_err());
    }

    #[test]
    fn test_blocked_metadata() {
        assert!(validate_external_url("http://169.254.169.254/latest/meta-data/").is_err());
        assert!(validate_external_url("http://metadata.google.internal/").is_err());
    }

    #[test]
    fn test_blocked_internal_hostnames() {
        assert!(validate_external_url("http://redis.internal/").is_err());
        assert!(validate_external_url("http://db.local/").is_err());
    }
}
