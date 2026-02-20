# CRIT-002: SSRF Vulnerability Fix

## Problem
Webhook URLs from database are used without validation, allowing SSRF attacks to internal services.

## Solution
Add URL validation utility and apply it to webhook handler.

## Changes

### New File: `crates/orthic-gateway/src/utils/url_validator.rs`

```rust
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

/// Validates that a URL is safe for outbound requests (prevents SSRF)
pub fn validate_external_url(url_str: &str) -> Result<(), String> {
    let url = Url::parse(url_str).map_err(|e| format!("invalid URL: {}", e))?;

    // Only allow http/https
    match url.scheme() {
        "http" | "https" => {}
        scheme => return Err(format!("disallowed scheme: {}", scheme)),
    }

    // Must have a host
    let host = url.host_str().ok_or("missing host")?;

    // Block private/internal IP ranges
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

    // Block metadata endpoints
    if host_lower == "169.254.169.254"
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".local")
    {
        return Err("internal hostname not allowed".to_string());
    }

    Ok(())
}

fn is_private_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => {
            ipv4.is_private()           // 10.x, 172.16-31.x, 192.168.x
                || ipv4.is_loopback()   // 127.x
                || ipv4.is_link_local() // 169.254.x
                || ipv4.is_broadcast()
                || ipv4.is_documentation()
                || ipv4.is_unspecified()
                || is_cgnat(ipv4)       // 100.64-127.x
        }
        IpAddr::V6(ipv6) => {
            ipv6.is_loopback()
                || ipv6.is_unspecified()
                || is_private_ipv6(ipv6)
        }
    }
}

fn is_cgnat(ip: &Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 100 && (64..=127).contains(&octets[1])
}

fn is_private_ipv6(ip: &Ipv6Addr) -> bool {
    let segments = ip.segments();
    // fc00::/7 (unique local), fe80::/10 (link local)
    (segments[0] & 0xfe00) == 0xfc00 || (segments[0] & 0xffc0) == 0xfe80
}
```

### File: `crates/orthic-gateway/src/pipeline/handlers/guardrails/webhook.rs`

Add validation before making request:

```rust
use crate::utils::url_validator::validate_external_url;

// In handle() method, before building request:
validate_external_url(&config.url)
    .map_err(|e| OrthicError::new(ErrorCode::INVALID_PARAM, format!("invalid webhook URL: {}", e)))?;
```

## Testing
- Test with various private IP formats
- Test with localhost variants
- Test with metadata endpoints
- Verify legitimate external URLs still work
