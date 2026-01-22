# CRIT-004: Refresh Token Double-Spend Fix

## Problem
Race condition between token family reuse check and token update allows stolen tokens to be refreshed.

## Solution
Use database row locking with `SELECT ... FOR UPDATE` on the session row.

## Changes

### File: `crates/orthic-user/src/auth/session.rs`

```rust
// Before
pub async fn refresh(&self, refresh_token: &str) -> Result<TokenPair, AuthError> {
    let token_info = self.jwt_service.decode_refresh_token(refresh_token)?;
    let token_hash = hash_token(refresh_token);

    let session = self.store.get_by_token_hash(&token_hash).await?
        .ok_or(AuthError::SessionNotFound(token_hash.clone()))?;

    // Check for token family reuse
    if self.store.check_family_reuse(&token_info.family, &session.id).await? {
        self.store.revoke_all_for_user(user_id).await?;
        return Err(AuthError::RefreshTokenReused);
    }

    // Update token
    // ...
}

// After
pub async fn refresh(&self, refresh_token: &str) -> Result<TokenPair, AuthError> {
    let token_info = self.jwt_service.decode_refresh_token(refresh_token)?;
    let token_hash = hash_token(refresh_token);

    // Use atomic refresh with row locking
    let result = self.store.atomic_refresh(
        &token_hash,
        &token_info.family,
        |session| {
            // Generate new token pair
            let new_family = uuid::Uuid::new_v4().to_string();
            let new_token_pair = self.jwt_service.generate_token_pair(
                &session.user_id,
                &session.id,
                &new_family,
            )?;
            Ok((new_family, new_token_pair))
        }
    ).await?;

    match result {
        RefreshResult::Success(token_pair) => Ok(token_pair),
        RefreshResult::TokenReused(user_id) => {
            self.store.revoke_all_for_user(&user_id).await?;
            Err(AuthError::RefreshTokenReused)
        }
        RefreshResult::NotFound => Err(AuthError::SessionNotFound(token_hash)),
    }
}
```

### File: `crates/orthic-user/src/auth/store/postgres/sessions.rs`

```rust
pub async fn atomic_refresh<F, T>(
    &self,
    token_hash: &str,
    expected_family: &str,
    generate_new: F,
) -> Result<RefreshResult<T>, AuthError>
where
    F: FnOnce(&Session) -> Result<(String, T), AuthError>,
{
    let mut tx = self.pool.begin().await?;

    // Lock the session row
    let session: Option<Session> = sqlx::query_as(
        r#"
        SELECT * FROM user_sessions
        WHERE token_hash = $1 AND revoked_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(token_hash)
    .fetch_optional(&mut *tx)
    .await?;

    let session = match session {
        Some(s) => s,
        None => {
            tx.rollback().await?;
            return Ok(RefreshResult::NotFound);
        }
    };

    // Check family reuse WITHIN the same transaction (row is locked)
    let reuse_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM user_sessions
        WHERE token_family = $1 AND id != $2 AND revoked_at IS NULL
        "#,
    )
    .bind(expected_family)
    .bind(&session.id)
    .fetch_one(&mut *tx)
    .await?;

    if reuse_count > 0 {
        tx.rollback().await?;
        return Ok(RefreshResult::TokenReused(session.user_id.clone()));
    }

    // Generate new token
    let (new_family, result) = generate_new(&session)?;
    let new_hash = hash_token(&new_family); // Simplified - actual impl differs

    // Update session with new token
    sqlx::query(
        r#"
        UPDATE user_sessions SET
            token_hash = $2,
            token_family = $3,
            last_active_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(&session.id)
    .bind(&new_hash)
    .bind(&new_family)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(RefreshResult::Success(result))
}

pub enum RefreshResult<T> {
    Success(T),
    TokenReused(String), // user_id
    NotFound,
}
```

## Testing
- Concurrent refresh attempts should fail all but one
- Reuse detection should trigger full revocation
