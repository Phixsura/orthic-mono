//! JWT service unit tests.
//!
//! External tests for JWT token generation, validation, and error handling.
//! These test the public API as exposed to library consumers.

use chrono::Duration;
use orthic_user::auth::{JwtConfig, JwtService};

fn create_test_jwt_service() -> JwtService {
    let config = JwtConfig {
        access_token_ttl: Duration::minutes(15),
        refresh_token_ttl: Duration::days(7),
        issuer: "test-issuer".to_string(),
        audience: Some("test-audience".to_string()),
    };

    // Use HS256 for testing (simpler than RSA keys)
    JwtService::new_hs256(b"test-secret-key-at-least-32-bytes", config)
}

#[test]
fn test_generate_token_pair() {
    let service = create_test_jwt_service();

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            Some("org_456"),
            Some("ws_456"),
            vec!["admin".to_string()],
            "sess_abc",
        )
        .expect("Failed to generate token pair");

    // Access token should be a valid JWT (3 parts separated by dots)
    assert!(!pair.access_token.token.is_empty());
    assert_eq!(pair.access_token.token.split('.').count(), 3);

    // Refresh token should also be a valid JWT
    assert!(!pair.refresh_token.token.is_empty());
    assert_eq!(pair.refresh_token.token.split('.').count(), 3);

    // Expiration should be set
    assert!(pair.access_token.expires_at > 0);
    assert!(pair.refresh_token.expires_at > 0);

    // Refresh token should expire after access token
    assert!(pair.refresh_token.expires_at > pair.access_token.expires_at);
}

#[test]
fn test_verify_access_token() {
    let service = create_test_jwt_service();

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            Some("org_456"),
            Some("ws_456"),
            vec!["admin".to_string()],
            "sess_abc",
        )
        .expect("Failed to generate token pair");

    let claims = service
        .verify_access_token(&pair.access_token.token)
        .expect("Failed to verify token");

    assert_eq!(claims.sub, "user_123");
    assert_eq!(claims.email, "test@example.com");
    assert_eq!(claims.org_id, Some("org_456".to_string()));
    assert_eq!(claims.roles, vec!["admin".to_string()]);
    assert_eq!(claims.iss, "test-issuer");
    assert_eq!(claims.sid, Some("sess_abc".to_string()));
}

#[test]
fn test_verify_invalid_token() {
    let service = create_test_jwt_service();

    let result = service.verify_access_token("invalid.token.here");
    assert!(result.is_err());
}

#[test]
fn test_verify_expired_token() {
    // Create service with very negative TTL to overcome default 60s leeway
    let config = JwtConfig {
        access_token_ttl: Duration::minutes(-5),
        refresh_token_ttl: Duration::minutes(-5),
        issuer: "test-issuer".to_string(),
        audience: None,
    };

    let service = JwtService::new_hs256(b"test-secret-key-at-least-32-bytes", config);

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_abc",
        )
        .expect("Failed to generate token pair");

    // Token should be expired (created with expiry 5 minutes in the past)
    let result = service.verify_access_token(&pair.access_token.token);
    assert!(result.is_err());
}

#[test]
fn test_verify_refresh_token() {
    let service = create_test_jwt_service();

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            None,
            None,
            vec![],
            "sess_xyz",
        )
        .expect("Failed to generate token pair");

    let info = service
        .verify_refresh_token(&pair.refresh_token.token)
        .expect("Failed to verify refresh token");

    assert_eq!(info.user_id, "user_123");
    assert_eq!(info.session_id, "sess_xyz");
    assert_eq!(info.family, pair.refresh_token.family);
}

#[test]
fn test_token_uniqueness() {
    let service = create_test_jwt_service();

    let pair1 = service
        .generate_token_pair("user_123", "test@example.com", None, None, vec![], "sess_1")
        .unwrap();

    let pair2 = service
        .generate_token_pair("user_123", "test@example.com", None, None, vec![], "sess_2")
        .unwrap();

    // Tokens should be unique due to different jti
    assert_ne!(pair1.access_token.token, pair2.access_token.token);
    assert_ne!(pair1.refresh_token.token, pair2.refresh_token.token);

    // Token families should be different
    assert_ne!(pair1.refresh_token.family, pair2.refresh_token.family);
}

#[test]
fn test_token_with_multiple_roles() {
    let service = create_test_jwt_service();

    let roles = vec![
        "admin".to_string(),
        "developer".to_string(),
        "viewer".to_string(),
    ];

    let pair = service
        .generate_token_pair(
            "user_123",
            "test@example.com",
            Some("org_456"),
            Some("ws_456"),
            roles.clone(),
            "sess_abc",
        )
        .unwrap();

    let claims = service
        .verify_access_token(&pair.access_token.token)
        .unwrap();
    assert_eq!(claims.roles, roles);
}

#[test]
fn test_token_without_organization() {
    let service = create_test_jwt_service();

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

    let claims = service
        .verify_access_token(&pair.access_token.token)
        .unwrap();
    assert!(claims.org_id.is_none());
    assert!(claims.roles.is_empty());
}

#[test]
fn test_issue_token_with_org() {
    let service = create_test_jwt_service();

    let token = service
        .issue_token_with_org(
            "user_123",
            Some("test@example.com"),
            "org_789",
            Some("ws_789"),
            Some("member"),
            Some("sess_test_123"),
        )
        .expect("Failed to issue token");

    let claims = service.verify_access_token(&token).unwrap();
    assert_eq!(claims.sub, "user_123");
    assert_eq!(claims.email, "test@example.com");
    assert_eq!(claims.org_id, Some("org_789".to_string()));
    assert_eq!(claims.roles, vec!["member".to_string()]);
}

#[test]
fn test_corrupted_token_signature() {
    let service = create_test_jwt_service();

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

    // Corrupt the signature
    let mut corrupted = pair.access_token.token.clone();
    corrupted.push_str("CORRUPTED");

    let result = service.verify_access_token(&corrupted);
    assert!(result.is_err());
}

#[test]
fn test_wrong_secret_verification() {
    let service1 = JwtService::new_hs256(b"secret-key-for-service-one-32by", JwtConfig::default());

    let service2 = JwtService::new_hs256(b"different-secret-for-service-tw", JwtConfig::default());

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

    // Token from service1 should not verify with service2
    let result = service2.verify_access_token(&pair.access_token.token);
    assert!(result.is_err());
}

#[test]
fn test_config_getter() {
    let config = JwtConfig {
        access_token_ttl: Duration::minutes(30),
        refresh_token_ttl: Duration::days(14),
        issuer: "custom-issuer".to_string(),
        audience: Some("custom-audience".to_string()),
    };

    let service = JwtService::new_hs256(b"test-secret-key-at-least-32-bytes", config.clone());

    assert_eq!(service.config().issuer, "custom-issuer");
    assert_eq!(
        service.config().audience,
        Some("custom-audience".to_string())
    );
}
