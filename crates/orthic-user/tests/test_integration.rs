//! Integration tests with PostgreSQL database.
//!
//! These tests require a running PostgreSQL database.
//! Run with: DATABASE_URL="postgres://localhost:5432/airlock_test" cargo test --test test_integration -- --ignored
//!
//! Tests are marked #[ignore] by default so they don't run in CI without setup.

use orthic_user::store::{ListUsersOptions, PgUserStore, UserStore};
use orthic_user::types::CreateUser;
use sqlx::PgPool;
use std::env;

/// Get database pool from DATABASE_URL env var.
async fn get_pool() -> Option<PgPool> {
    let url = env::var("DATABASE_URL").ok()?;
    PgPool::connect(&url).await.ok()
}

/// Helper to generate unique test email.
fn test_email() -> String {
    format!("inttest_{}@example.com", uuid::Uuid::new_v4())
}

#[tokio::test]
#[ignore = "requires PostgreSQL database"]
async fn test_user_create_and_read() {
    let pool = match get_pool().await {
        Some(p) => p,
        None => {
            eprintln!("Skipping test: DATABASE_URL not set");
            return;
        }
    };

    let store = PgUserStore::new(pool);
    let email = test_email();

    // Create user
    let create = CreateUser {
        email: email.clone(),
        display_name: Some("Integration Test User".into()),
        password_hash: Some("$argon2id$v=19$m=19456,t=2,p=1$hash".into()),
        locale: Some("en-US".into()),
        phone: None,
    };

    let user = store.create(create).await.expect("Failed to create user");
    assert!(user.id.starts_with("usr_"));
    assert_eq!(user.email, email);
    assert_eq!(user.display_name, Some("Integration Test User".into()));

    // Read by ID
    let fetched = store.get_by_id(&user.id).await.expect("Failed to get user");
    assert!(fetched.is_some());
    assert_eq!(fetched.unwrap().id, user.id);

    // Read by email
    let fetched = store
        .get_by_email(&email)
        .await
        .expect("Failed to get by email");
    assert!(fetched.is_some());
    assert_eq!(fetched.unwrap().id, user.id);

    // Delete user
    store.delete(&user.id).await.expect("Failed to delete user");

    // Verify deleted (soft delete)
    let deleted = store
        .get_by_id(&user.id)
        .await
        .expect("Failed to check deleted");
    assert!(deleted.is_none(), "User should be soft-deleted");
}

#[tokio::test]
#[ignore = "requires PostgreSQL database"]
async fn test_user_list_pagination() {
    let pool = match get_pool().await {
        Some(p) => p,
        None => {
            eprintln!("Skipping test: DATABASE_URL not set");
            return;
        }
    };

    let store = PgUserStore::new(pool);

    // Create multiple users
    let mut created_ids = Vec::new();
    for i in 0..5 {
        let user = store
            .create(CreateUser {
                email: format!("pagination_inttest_{}_{}", i, uuid::Uuid::new_v4()),
                display_name: Some(format!("User {}", i)),
                password_hash: None,
                locale: None,
                phone: None,
            })
            .await
            .expect("Failed to create user");
        created_ids.push(user.id);
    }

    // List with limit
    let options = ListUsersOptions {
        limit: 3,
        offset: 0,
        status: None,
        search: None,
        organization_id: None,
    };
    let users = store.list(options).await.expect("Failed to list users");
    assert!(users.len() <= 3);

    // Count
    let count = store
        .count(ListUsersOptions {
            limit: 100,
            offset: 0,
            status: None,
            search: None,
            organization_id: None,
        })
        .await
        .expect("Failed to count");
    assert!(count >= 5);

    // Cleanup
    for id in created_ids {
        let _ = store.delete(&id).await;
    }
}

#[tokio::test]
#[ignore = "requires PostgreSQL database"]
async fn test_duplicate_email_error() {
    let pool = match get_pool().await {
        Some(p) => p,
        None => {
            eprintln!("Skipping test: DATABASE_URL not set");
            return;
        }
    };

    let store = PgUserStore::new(pool);
    let email = test_email();

    // Create first user
    let user1 = store
        .create(CreateUser {
            email: email.clone(),
            display_name: None,
            password_hash: None,
            locale: None,
            phone: None,
        })
        .await
        .expect("Failed to create first user");

    // Try to create second user with same email
    let result = store
        .create(CreateUser {
            email: email.clone(),
            display_name: None,
            password_hash: None,
            locale: None,
            phone: None,
        })
        .await;

    assert!(result.is_err(), "Should fail with duplicate email");

    // Cleanup
    let _ = store.delete(&user1.id).await;
}

#[tokio::test]
#[ignore = "requires PostgreSQL database"]
async fn test_failed_login_tracking() {
    let pool = match get_pool().await {
        Some(p) => p,
        None => {
            eprintln!("Skipping test: DATABASE_URL not set");
            return;
        }
    };

    let store = PgUserStore::new(pool);
    let email = test_email();

    let user = store
        .create(CreateUser {
            email: email.clone(),
            display_name: None,
            password_hash: None,
            locale: None,
            phone: None,
        })
        .await
        .expect("Failed to create user");

    // Increment failed login count
    store
        .increment_failed_logins(&user.id)
        .await
        .expect("Failed to increment");
    store
        .increment_failed_logins(&user.id)
        .await
        .expect("Failed to increment");

    let updated = store
        .get_by_id(&user.id)
        .await
        .expect("Failed to get")
        .unwrap();
    assert_eq!(
        updated.failed_login_count, 2,
        "Failed login count should be 2"
    );

    // Cleanup
    let _ = store.delete(&user.id).await;
}

#[tokio::test]
#[ignore = "requires PostgreSQL database"]
async fn test_password_hash_storage() {
    let pool = match get_pool().await {
        Some(p) => p,
        None => {
            eprintln!("Skipping test: DATABASE_URL not set");
            return;
        }
    };

    let store = PgUserStore::new(pool);
    let email = test_email();
    let password_hash = "$argon2id$v=19$m=19456,t=2,p=1$somesalt$somehash";

    let user = store
        .create(CreateUser {
            email: email.clone(),
            display_name: None,
            password_hash: Some(password_hash.to_string()),
            locale: None,
            phone: None,
        })
        .await
        .expect("Failed to create user");

    // Verify password hash is stored
    let stored_hash = store
        .get_password_hash(&user.id)
        .await
        .expect("Failed to get hash");
    assert!(stored_hash.is_some());
    assert_eq!(stored_hash.unwrap(), password_hash);

    // Cleanup
    let _ = store.delete(&user.id).await;
}

#[tokio::test]
#[ignore = "requires PostgreSQL database"]
async fn test_user_not_found() {
    let pool = match get_pool().await {
        Some(p) => p,
        None => {
            eprintln!("Skipping test: DATABASE_URL not set");
            return;
        }
    };

    let store = PgUserStore::new(pool);

    // Try to get non-existent user
    let result = store
        .get_by_id("usr_nonexistent123")
        .await
        .expect("Query should succeed");
    assert!(result.is_none());

    let result = store
        .get_by_email("nonexistent@example.com")
        .await
        .expect("Query should succeed");
    assert!(result.is_none());
}
