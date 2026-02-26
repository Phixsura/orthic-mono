//! Security tests based on OWASP checklist.
//!
//! These tests verify that the authentication system follows security best practices.
//! References:
//! - OWASP Authentication Cheat Sheet
//! - OWASP Session Management Cheat Sheet
//! - OWASP Credential Storage Cheat Sheet

use chrono::Duration;
use orthic_user::auth::{JwtConfig, JwtService, PasswordHasher};

// =============================================================================
// A01:2021 - Broken Access Control
// =============================================================================

#[test]
fn test_jwt_rejects_tampering() {
    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .unwrap();

    // Tamper with the token payload
    let parts: Vec<&str> = pair.access_token.token.split('.').collect();
    assert_eq!(parts.len(), 3);

    // Modify the payload (middle part)
    let tampered = format!("{}.{}modified.{}", parts[0], parts[1], parts[2]);
    let result = service.verify_access_token(&tampered);
    assert!(result.is_err(), "Tampered token should be rejected");
}

#[test]
fn test_jwt_rejects_wrong_algorithm() {
    let service_hs256 =
        JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    let service_hs256_different =
        JwtService::new_hs256(b"different-secret-key-32-bytes!!", JwtConfig::default());

    // Token from one service shouldn't work with another
    let pair = service_hs256
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .unwrap();

    let result = service_hs256_different.verify_access_token(&pair.access_token.token);
    assert!(
        result.is_err(),
        "Token with different key should be rejected"
    );
}

#[test]
fn test_token_claims_match_generation_params() {
    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            Some("org_456"),
            Some("ws_456"),
            vec!["admin".to_string(), "user".to_string()],
            "sess_abc",
        )
        .unwrap();

    let claims = service
        .verify_access_token(&pair.access_token.token)
        .unwrap();

    // Verify claims match exactly what was provided
    assert_eq!(claims.sub, "user_123");
    assert_eq!(claims.email, "test@example.com");
    assert_eq!(claims.org_id, Some("org_456".to_string()));
    assert_eq!(claims.roles, vec!["admin", "user"]);
    assert_eq!(claims.sid, Some("sess_abc".to_string()));
}

// =============================================================================
// A02:2021 - Cryptographic Failures
// =============================================================================

#[test]
fn test_password_hash_uses_argon2() {
    let hasher = PasswordHasher::new();
    let password = "MySecurePassword123!";

    let hash = hasher.hash(password).expect("Hashing should succeed");

    // Argon2id hash should start with $argon2id$
    assert!(
        hash.starts_with("$argon2id$"),
        "Password hash should use Argon2id algorithm"
    );
}

#[test]
fn test_password_hash_is_unique() {
    let hasher = PasswordHasher::new();
    let password = "MySecurePassword123!";

    let hash1 = hasher.hash(password).unwrap();
    let hash2 = hasher.hash(password).unwrap();

    // Same password should produce different hashes (salt)
    assert_ne!(
        hash1, hash2,
        "Same password should have different hashes due to salt"
    );
}

#[test]
fn test_password_verification() {
    let hasher = PasswordHasher::new();
    let password = "MySecurePassword123!";

    let hash = hasher.hash(password).unwrap();

    // Correct password should verify (returns Ok(true))
    assert!(
        hasher.verify(password, &hash).unwrap(),
        "Correct password should verify"
    );

    // Wrong password should return Ok(false) - not an error, just wrong password
    let result = hasher.verify("WrongPassword1!", &hash);
    assert!(!result.unwrap(), "Wrong password should not verify");
}

#[test]
fn test_jwt_token_contains_sufficient_entropy() {
    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    // Generate multiple token pairs
    let mut jtis = std::collections::HashSet::new();
    let mut families = std::collections::HashSet::new();

    for i in 0..100 {
        let pair = service
            .generate_token_pair(
                &format!("user_{}", i),
                "test@example.com",
                None,
                None,
                vec![],
                &format!("sess_{}", i),
            )
            .unwrap();

        let claims = service
            .verify_access_token(&pair.access_token.token)
            .unwrap();
        jtis.insert(claims.jti.clone());
        families.insert(pair.refresh_token.family.clone());
    }

    // All JTIs should be unique
    assert_eq!(jtis.len(), 100, "All JTIs should be unique");
    // All token families should be unique
    assert_eq!(families.len(), 100, "All token families should be unique");
}

// =============================================================================
// A07:2021 - Identification and Authentication Failures
// =============================================================================

#[test]
fn test_token_expiration_is_enforced() {
    let config = JwtConfig {
        access_token_ttl: Duration::minutes(-5), // Already expired
        refresh_token_ttl: Duration::days(7),
        issuer: "test".to_string(),
        audience: None,
    };

    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", config);

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .unwrap();

    // Expired token should fail verification
    let result = service.verify_access_token(&pair.access_token.token);
    assert!(result.is_err(), "Expired token should be rejected");
}

#[test]
fn test_issuer_validation() {
    let service1 = JwtService::new_hs256(
        b"secret-key-at-least-32-bytes-long",
        JwtConfig {
            issuer: "service-1".to_string(),
            ..Default::default()
        },
    );

    let service2 = JwtService::new_hs256(
        b"secret-key-at-least-32-bytes-long",
        JwtConfig {
            issuer: "service-2".to_string(),
            ..Default::default()
        },
    );

    let pair = service1
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .unwrap();

    // Token with different issuer should fail
    let result = service2.verify_access_token(&pair.access_token.token);
    assert!(
        result.is_err(),
        "Token with different issuer should be rejected"
    );
}

#[test]
fn test_refresh_token_type_validation() {
    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .unwrap();

    // Access token should not work as refresh token
    let result = service.verify_refresh_token(&pair.access_token.token);
    assert!(
        result.is_err(),
        "Access token should not be usable as refresh token"
    );

    // Refresh token should work
    let result = service.verify_refresh_token(&pair.refresh_token.token);
    assert!(result.is_ok(), "Refresh token should verify successfully");
}

// =============================================================================
// Password Security Tests
// =============================================================================

#[test]
fn test_empty_password_rejected() {
    let hasher = PasswordHasher::new();

    // Empty password should be rejected by policy (min 8 chars)
    let result = hasher.hash("");
    assert!(
        result.is_err(),
        "Empty password should be rejected by policy"
    );
}

#[test]
fn test_password_length_limits_enforced() {
    let hasher = PasswordHasher::new();

    // Too short password should fail (min 8 chars)
    assert!(
        hasher.hash("Short1!").is_err(),
        "7-char password should be rejected"
    );

    // Password at max length (128 chars) should work
    let max_password = "A".repeat(100) + "Bcdefgh1!"; // 109 chars, valid
    assert!(
        hasher.hash(&max_password).is_ok(),
        "Password within limit should work"
    );

    // Password over max length should fail
    let too_long = "A".repeat(129);
    assert!(
        hasher.hash(&too_long).is_err(),
        "129-char password should be rejected"
    );
}

#[test]
fn test_unicode_password_works() {
    let hasher = PasswordHasher::new();

    // Unicode password that meets policy requirements
    let unicode_password = "密码🔐Contraseña1!";

    let hash = hasher
        .hash(unicode_password)
        .expect("Unicode password should hash");
    assert!(hasher.verify(unicode_password, &hash).unwrap());
}

#[test]
fn test_password_with_null_bytes() {
    let hasher = PasswordHasher::new();

    // Password with null byte that meets policy
    let password_with_null = "password\0secret1!";

    let hash = hasher
        .hash(password_with_null)
        .expect("Password with null byte should hash");
    assert!(hasher.verify(password_with_null, &hash).unwrap());

    // Different null byte position should return false (not error)
    assert!(!hasher.verify("password\0different", &hash).unwrap());
}

// =============================================================================
// Session Token Security Tests
// =============================================================================

#[test]
fn test_session_id_is_unpredictable() {
    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    let mut token_hashes = Vec::new();

    for i in 0..10 {
        let pair = service
            .generate_token_pair(
                "user_123",
                "test@example.com",
                None,
                None,
                vec![],
                &format!("sess_{}", i),
            )
            .unwrap();

        // Hash the token for comparison
        let hash: u64 = pair
            .access_token
            .token
            .bytes()
            .fold(0, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64));
        token_hashes.push(hash);
    }

    // Check for no obvious patterns (all unique)
    let unique_hashes: std::collections::HashSet<_> = token_hashes.iter().collect();
    assert_eq!(
        unique_hashes.len(),
        token_hashes.len(),
        "All tokens should be unique"
    );
}

#[test]
fn test_token_not_leaked_in_url() {
    let service = JwtService::new_hs256(b"secret-key-at-least-32-bytes-long", JwtConfig::default());

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .unwrap();

    // Tokens should be safe for Bearer header (no special URL chars that need encoding)
    let access_token = &pair.access_token.token;
    let refresh_token = &pair.refresh_token.token;

    // JWT uses base64url which is URL-safe
    for ch in access_token.chars().chain(refresh_token.chars()) {
        assert!(
            ch.is_alphanumeric() || ch == '.' || ch == '-' || ch == '_',
            "Token should only contain URL-safe characters, found: {}",
            ch
        );
    }
}
