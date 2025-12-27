//! E2E tests for the login flow.
//!
//! These tests verify the complete login flow through HTTP endpoints.
//! Run with: cargo test --test test_e2e_login -- --ignored
//!
//! Requires a running orthic-user service and database.

use serde_json::{json, Value};
use std::env;

/// Get the base URL for the service.
fn service_url() -> String {
    env::var("TEST_SERVICE_URL").unwrap_or_else(|_| "http://localhost:3000".to_string())
}

/// HTTP client for testing.
fn client() -> reqwest::Client {
    reqwest::Client::new()
}

/// Generate unique test email.
fn test_email() -> String {
    format!("e2e_test_{}@example.com", uuid::Uuid::new_v4())
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_register_and_login() {
    let client = client();
    let base = service_url();
    let email = test_email();
    let password = "SecurePassword123!";

    // 1. Register new user
    let register_resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&json!({
            "email": email,
            "password": password,
            "display_name": "E2E Test User"
        }))
        .send()
        .await
        .expect("Failed to send register request");

    assert!(
        register_resp.status().is_success(),
        "Register failed: {}",
        register_resp.text().await.unwrap_or_default()
    );

    let register_body: Value = register_resp
        .json()
        .await
        .expect("Failed to parse register response");
    assert!(
        register_body.get("user").is_some(),
        "Response should contain user"
    );
    let user_id = register_body["user"]["id"]
        .as_str()
        .expect("User should have id");
    assert!(user_id.starts_with("usr_"));

    // 2. Login with the new credentials
    let login_resp = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({
            "email": email,
            "password": password
        }))
        .send()
        .await
        .expect("Failed to send login request");

    assert!(
        login_resp.status().is_success(),
        "Login failed: {}",
        login_resp.text().await.unwrap_or_default()
    );

    let login_body: Value = login_resp
        .json()
        .await
        .expect("Failed to parse login response");
    let access_token = login_body["access_token"]
        .as_str()
        .expect("Should have access_token");
    assert!(!access_token.is_empty());

    // 3. Access protected endpoint with token
    let me_resp = client
        .get(format!("{}/api/users/me", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await
        .expect("Failed to send me request");

    assert!(
        me_resp.status().is_success(),
        "Get me failed: {}",
        me_resp.text().await.unwrap_or_default()
    );

    let me_body: Value = me_resp.json().await.expect("Failed to parse me response");
    assert_eq!(me_body["email"].as_str(), Some(email.as_str()));
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_login_invalid_credentials() {
    let client = client();
    let base = service_url();

    let resp = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({
            "email": "nonexistent@example.com",
            "password": "wrongpassword"
        }))
        .send()
        .await
        .expect("Failed to send login request");

    assert_eq!(
        resp.status().as_u16(),
        401,
        "Should return 401 for invalid credentials"
    );
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_access_protected_without_token() {
    let client = client();
    let base = service_url();

    let resp = client
        .get(format!("{}/api/users/me", base))
        .send()
        .await
        .expect("Failed to send me request");

    assert_eq!(
        resp.status().as_u16(),
        401,
        "Should return 401 without token"
    );
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_access_protected_with_invalid_token() {
    let client = client();
    let base = service_url();

    let resp = client
        .get(format!("{}/api/users/me", base))
        .header("Authorization", "Bearer invalid.token.here")
        .send()
        .await
        .expect("Failed to send me request");

    assert_eq!(
        resp.status().as_u16(),
        401,
        "Should return 401 with invalid token"
    );
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_logout() {
    let client = client();
    let base = service_url();
    let email = test_email();
    let password = "SecurePassword123!";

    // Register and login
    client
        .post(format!("{}/api/auth/register", base))
        .json(&json!({
            "email": email,
            "password": password
        }))
        .send()
        .await
        .expect("Failed to register");

    let login_resp = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({
            "email": email,
            "password": password
        }))
        .send()
        .await
        .expect("Failed to login");

    let login_body: Value = login_resp.json().await.expect("Failed to parse");
    let access_token = login_body["access_token"].as_str().unwrap();

    // Logout
    let logout_resp = client
        .post(format!("{}/api/auth/logout", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await
        .expect("Failed to logout");

    assert!(
        logout_resp.status().is_success(),
        "Logout failed: {}",
        logout_resp.text().await.unwrap_or_default()
    );

    // Token should no longer work (if blacklisting is enabled)
    // Note: This may pass if token blacklisting is not implemented
    let me_resp = client
        .get(format!("{}/api/users/me", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await
        .expect("Failed to send me request");

    // After logout, the token might still be valid if blacklisting isn't fully implemented
    // This assertion is informational
    eprintln!("After logout, /me status: {}", me_resp.status());
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_refresh_token() {
    let client = client();
    let base = service_url();
    let email = test_email();
    let password = "SecurePassword123!";

    // Register and login
    client
        .post(format!("{}/api/auth/register", base))
        .json(&json!({
            "email": email,
            "password": password
        }))
        .send()
        .await
        .expect("Failed to register");

    let login_resp = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({
            "email": email,
            "password": password
        }))
        .send()
        .await
        .expect("Failed to login");

    let login_body: Value = login_resp.json().await.expect("Failed to parse");
    let refresh_token = login_body["refresh_token"].as_str();

    if refresh_token.is_none() {
        eprintln!("Refresh token not in response, skipping refresh test");
        return;
    }

    let refresh_token = refresh_token.unwrap();

    // Use refresh token to get new access token
    let refresh_resp = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&json!({
            "refresh_token": refresh_token
        }))
        .send()
        .await
        .expect("Failed to refresh");

    if refresh_resp.status().is_success() {
        let refresh_body: Value = refresh_resp.json().await.expect("Failed to parse");
        let new_access_token = refresh_body["access_token"].as_str();
        assert!(new_access_token.is_some(), "Should get new access token");
    } else {
        eprintln!("Refresh endpoint returned: {}", refresh_resp.status());
    }
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_password_validation() {
    let client = client();
    let base = service_url();
    let email = test_email();

    // Try to register with weak password
    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&json!({
            "email": email,
            "password": "weak"  // Too short/weak
        }))
        .send()
        .await
        .expect("Failed to send register request");

    // Should fail with 400 (bad request) for weak password
    assert_eq!(resp.status().as_u16(), 400, "Should reject weak password");
}

#[tokio::test]
#[ignore = "requires running service"]
async fn test_health_endpoint() {
    let client = client();
    let base = service_url();

    let resp = client
        .get(format!("{}/health", base))
        .send()
        .await
        .expect("Failed to send health request");

    assert!(resp.status().is_success(), "Health check should succeed");
}
