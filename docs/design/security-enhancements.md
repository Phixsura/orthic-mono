# Security Enhancements Design

## Overview

This document outlines security improvements for Orthic Gateway addressing:
1. API Key memory protection
2. Request signature verification
3. Provider API Key encryption (BYOK scenario)

## 1. API Key Memory Protection

### Problem

Provider API Keys are stored as plaintext `String` in memory:

```rust
// Current implementation - plaintext in memory
pub struct Provider {
    pub api_key: Option<String>,  // Exposed in memory dumps
}
```

**Risk**: Memory dumps, core dumps, or heap inspection could leak credentials.

### Solution: `secrecy` Crate Integration

Use the `secrecy` crate to wrap sensitive data with automatic zeroization.

#### Implementation

```rust
use secrecy::{Secret, ExposeSecret, Zeroize};

pub struct Provider {
    pub api_key: Option<Secret<String>>,  // Auto-zeroize on drop
}

// Only expose when needed
fn forward_request(&self, provider: &Provider) {
    if let Some(key) = &provider.api_key {
        // Brief exposure, destroyed after use
        let header_value = format!("Bearer {}", key.expose_secret());
        // header_value drops normally after scope
    }
}
```

#### Benefits

- Zero runtime overhead (compile-time protection)
- Automatic memory zeroization on drop
- Debug/Display traits automatically redact content
- No external service dependency

#### Dependencies

```toml
# Cargo.toml
[dependencies]
secrecy = { version = "0.10", features = ["serde"] }
```

#### Database Integration

```rust
// Custom sqlx decode
impl<'r> sqlx::FromRow<'r, PgRow> for Provider {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            api_key: row.try_get::<Option<String>, _>("api_key")?
                .map(Secret::new),
            // ...
        })
    }
}
```

### Future: Secrets Manager Integration

For enterprise deployments, integrate with external secrets managers.

```rust
#[async_trait]
pub trait SecretsProvider: Send + Sync {
    async fn get_secret(&self, key: &str) -> Result<Secret<String>, Error>;
    async fn rotate_secret(&self, key: &str) -> Result<(), Error>;
}

// Multiple backend implementations
pub struct VaultSecretsProvider { /* HashiCorp Vault */ }
pub struct AwsSecretsProvider { /* AWS Secrets Manager */ }
pub struct EnvSecretsProvider { /* Environment variables, for dev */ }

pub struct Provider {
    pub api_key_ref: Option<String>,  // Store only reference ID
}

// Fetch dynamically when needed
async fn get_api_key(&self, provider: &Provider) -> Result<Secret<String>> {
    match &provider.api_key_ref {
        Some(ref_id) => self.secrets.get_secret(ref_id).await,
        None => Err(Error::NoApiKey),
    }
}
```

#### Secrets Manager Benefits

- Centralized key management
- Automatic rotation support
- Audit logging

#### Secrets Manager Drawbacks

- Added latency (network calls)
- Requires additional infrastructure

---

## 2. Request Signature Verification

### Problem

Client requests have no tamper-protection mechanism:

```
Client -> Gateway: POST /v1/chat/completions
                   Authorization: Bearer sk-air-xxx
                   Body: {"model": "...", "messages": [...]}

                   # No integrity verification
```

**Risk**: Man-in-the-middle could modify request content (mitigated by HTTPS).

### Solution: HMAC-SHA256 Request Signing

#### Signature Calculation

```
signature = HMAC-SHA256(
    key = API_KEY,
    message = HTTP_METHOD + "\n" +
              REQUEST_PATH + "\n" +
              TIMESTAMP + "\n" +
              NONCE + "\n" +
              SHA256(REQUEST_BODY)
)
```

#### Request Header Format

```http
POST /v1/chat/completions HTTP/1.1
Authorization: Bearer sk-air-xxx
X-Signature-Timestamp: 1703145600
X-Signature-Nonce: abc123def456
X-Signature: base64(hmac_signature)
Content-Type: application/json

{"model": "...", "messages": [...]}
```

### Implementation

#### Configuration

```rust
// crates/orthic-gateway/src/signature.rs

#[derive(Debug, Clone)]
pub struct SignatureConfig {
    /// Enable signature verification
    pub enabled: bool,
    /// Timestamp tolerance (seconds), prevents replay attacks
    pub timestamp_tolerance_secs: u64,
    /// Nonce cache TTL (seconds)
    pub nonce_ttl_secs: u64,
}

impl Default for SignatureConfig {
    fn default() -> Self {
        Self {
            enabled: false,  // Disabled by default for backward compatibility
            timestamp_tolerance_secs: 300,  // 5 minutes
            nonce_ttl_secs: 600,  // 10 minutes
        }
    }
}
```

#### Verifier

```rust
use hmac::{Hmac, Mac};
use sha2::Sha256;
use base64::{Engine, engine::general_purpose::STANDARD};

type HmacSha256 = Hmac<Sha256>;

pub struct SignatureVerifier {
    config: SignatureConfig,
    nonce_cache: NonceCache,  // Redis-backed
}

impl SignatureVerifier {
    /// Verify request signature
    pub async fn verify(
        &self,
        api_key: &str,
        method: &str,
        path: &str,
        timestamp: &str,
        nonce: &str,
        body_hash: &[u8],
        signature: &str,
    ) -> Result<(), SignatureError> {
        // 1. Check timestamp
        let ts: i64 = timestamp.parse()
            .map_err(|_| SignatureError::InvalidTimestamp)?;
        let now = chrono::Utc::now().timestamp();
        if (now - ts).abs() > self.config.timestamp_tolerance_secs as i64 {
            return Err(SignatureError::TimestampExpired);
        }

        // 2. Check nonce (replay prevention)
        if !self.nonce_cache.try_insert(nonce).await? {
            return Err(SignatureError::NonceReused);
        }

        // 3. Calculate expected signature
        let message = format!(
            "{}\n{}\n{}\n{}\n{}",
            method,
            path,
            timestamp,
            nonce,
            hex::encode(body_hash)
        );

        let mut mac = HmacSha256::new_from_slice(api_key.as_bytes())
            .map_err(|_| SignatureError::InvalidKey)?;
        mac.update(message.as_bytes());
        let expected = STANDARD.encode(mac.finalize().into_bytes());

        // 4. Constant-time comparison
        if !constant_time_eq(signature.as_bytes(), expected.as_bytes()) {
            return Err(SignatureError::InvalidSignature);
        }

        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SignatureError {
    #[error("invalid timestamp format")]
    InvalidTimestamp,
    #[error("timestamp expired")]
    TimestampExpired,
    #[error("nonce already used")]
    NonceReused,
    #[error("invalid api key")]
    InvalidKey,
    #[error("invalid signature")]
    InvalidSignature,
    #[error("signature required")]
    SignatureRequired,
}
```

#### Nonce Cache (Redis)

```rust
// crates/orthic-gateway/src/signature/nonce.rs

pub struct NonceCache {
    redis: ConnectionManager,
    ttl_secs: u64,
}

impl NonceCache {
    /// Try to insert nonce, returns true if new
    pub async fn try_insert(&self, nonce: &str) -> Result<bool, Error> {
        let key = format!("sig:nonce:{}", nonce);
        let result: bool = redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("NX")  // Only set if not exists
            .arg("EX")
            .arg(self.ttl_secs)
            .query_async(&mut self.redis.clone())
            .await?;
        Ok(result)
    }
}
```

#### Pipeline Integration

```rust
// Add signature verification in auth handler
impl AuthHandler {
    async fn handle(&self, ctx: &mut PipelineContext) -> Result<()> {
        // ... existing API Key verification ...

        // If signature verification is enabled
        if self.signature_config.enabled {
            self.verify_signature(ctx).await?;
        }

        Ok(())
    }

    async fn verify_signature(&self, ctx: &PipelineContext) -> Result<()> {
        let timestamp = ctx.headers.get("x-signature-timestamp")
            .ok_or(SignatureError::SignatureRequired)?;
        let nonce = ctx.headers.get("x-signature-nonce")
            .ok_or(SignatureError::SignatureRequired)?;
        let signature = ctx.headers.get("x-signature")
            .ok_or(SignatureError::SignatureRequired)?;

        // Calculate request body hash
        let body_hash = Sha256::digest(&ctx.body);

        self.verifier.verify(
            &ctx.api_key,
            ctx.method.as_str(),
            ctx.path.as_str(),
            timestamp.to_str()?,
            nonce.to_str()?,
            &body_hash,
            signature.to_str()?,
        ).await
    }
}
```

### Client SDK Example

#### Python

```python
import hmac
import hashlib
import base64
import time
import uuid

class Orthic GatewayClient:
    def __init__(self, api_key: str, sign_requests: bool = False):
        self.api_key = api_key
        self.sign_requests = sign_requests

    def _sign_request(self, method: str, path: str, body: bytes) -> dict:
        timestamp = str(int(time.time()))
        nonce = uuid.uuid4().hex
        body_hash = hashlib.sha256(body).hexdigest()

        message = f"{method}\n{path}\n{timestamp}\n{nonce}\n{body_hash}"
        signature = base64.b64encode(
            hmac.new(
                self.api_key.encode(),
                message.encode(),
                hashlib.sha256
            ).digest()
        ).decode()

        return {
            "X-Signature-Timestamp": timestamp,
            "X-Signature-Nonce": nonce,
            "X-Signature": signature,
        }

    def chat(self, messages: list, **kwargs):
        body = json.dumps({"messages": messages, **kwargs}).encode()
        headers = {"Authorization": f"Bearer {self.api_key}"}

        if self.sign_requests:
            headers.update(self._sign_request("POST", "/v1/chat/completions", body))

        return requests.post(
            self.base_url + "/v1/chat/completions",
            headers=headers,
            data=body
        )
```

#### JavaScript/TypeScript

```typescript
import crypto from 'crypto';

class Orthic GatewayClient {
  constructor(
    private apiKey: string,
    private signRequests: boolean = false
  ) {}

  private signRequest(method: string, path: string, body: string): Record<string, string> {
    const timestamp = Math.floor(Date.now() / 1000).toString();
    const nonce = crypto.randomUUID().replace(/-/g, '');
    const bodyHash = crypto.createHash('sha256').update(body).digest('hex');

    const message = `${method}\n${path}\n${timestamp}\n${nonce}\n${bodyHash}`;
    const signature = crypto
      .createHmac('sha256', this.apiKey)
      .update(message)
      .digest('base64');

    return {
      'X-Signature-Timestamp': timestamp,
      'X-Signature-Nonce': nonce,
      'X-Signature': signature,
    };
  }

  async chat(messages: Message[], options?: ChatOptions): Promise<Response> {
    const body = JSON.stringify({ messages, ...options });
    const headers: Record<string, string> = {
      'Authorization': `Bearer ${this.apiKey}`,
      'Content-Type': 'application/json',
    };

    if (this.signRequests) {
      Object.assign(headers, this.signRequest('POST', '/v1/chat/completions', body));
    }

    return fetch(`${this.baseUrl}/v1/chat/completions`, {
      method: 'POST',
      headers,
      body,
    });
  }
}
```

---

## Configuration

```toml
# config/orthic.yaml

[security]
# API Key memory protection (always enabled)
secure_memory = true

# Request signature verification (optional)
[security.signature]
enabled = false  # Enable in production for high-security clients
timestamp_tolerance_secs = 300
nonce_ttl_secs = 600

# Secrets Manager (optional)
[security.secrets]
provider = "env"  # env | vault | aws
# vault_addr = "https://vault.example.com"
# vault_token_path = "/run/secrets/vault-token"
```

---

## Implementation Priority

| Phase | Task | Complexity | Impact |
|-------|------|------------|--------|
| P1 | `secrecy` crate integration | Low | Immediate memory protection |
| P2 | Signature verification (optional) | Medium | High-security client option |
| P3 | Secrets Manager integration | High | Enterprise key management |

## Security Considerations

### Memory Protection
- Secrets are zeroized on drop, preventing heap inspection attacks
- Debug/Display traits never expose actual values
- Minimal exposure window during forwarding

### Signature Verification
- HMAC-SHA256 provides cryptographic integrity
- Timestamp prevents replay attacks outside tolerance window
- Nonce prevents replay within tolerance window
- Constant-time comparison prevents timing attacks

### Backward Compatibility
- Signature verification is opt-in (disabled by default)
- Existing clients continue to work without modification
- Gradual rollout possible per API key or endpoint

---

## 3. Provider API Key Encryption (BYOK)

### Problem

When users create their own Providers (BYOK - Bring Your Own Key), we need to:
- Store their LLM API Keys securely (encrypted at rest)
- Support multi-tenant scenarios (user, team, organization)
- Handle user departure (resignation, account deletion)

### Design Principles

**Simplicity over flexibility**: Avoid complex inheritance chains that increase mental burden.

```
Core Principle: Resources are either "personal" or "organizational" - no middle ground.
```

### Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    Simplified Encryption Model                  │
│                                                                 │
│   Platform Default DEK ─────┐  (for users without organization) │
│                             │                                   │
│   ┌─────────────────────────┴─────────────────────────────┐    │
│   │                    Organization A                      │    │
│   │                                                        │    │
│   │    Org DEK ◄── All resources in org share this DEK     │    │
│   │       │                                                │    │
│   │       ├── Provider (org) ── Shared org API Key         │    │
│   │       ├── Provider (user:Alice) ── Alice's personal    │    │
│   │       └── Provider (user:Bob) ── Bob's personal        │    │
│   │                                                        │    │
│   │    When Alice leaves:                                  │    │
│   │    - Org resources: unaffected                         │    │
│   │    - Alice's resources: delete/transfer/convert to org │    │
│   │    - Encryption key: unchanged (always Org DEK)        │    │
│   └────────────────────────────────────────────────────────┘    │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

### Key Types

| Key Type | Purpose | Storage | Notes |
|----------|---------|---------|-------|
| Gateway API Key | Client authenticates to Orthic Gateway | Hash only | Never need plaintext |
| Provider API Key | Orthic Gateway forwards to LLM | Encrypted | Need plaintext for forwarding |

### Schema

```sql
-- Organization-level encryption keys only (simple!)
CREATE TABLE organization_encryption_keys (
    organization_id VARCHAR(32) PRIMARY KEY REFERENCES organizations(id),
    encrypted_dek BYTEA NOT NULL,        -- DEK encrypted with Master Key
    dek_nonce BYTEA NOT NULL,
    version INT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    rotated_at TIMESTAMPTZ
);

-- Extend providers table with encryption fields
ALTER TABLE model_providers
    ADD COLUMN api_key_encrypted BYTEA,
    ADD COLUMN api_key_nonce BYTEA;
    -- No encryption_key_id needed - derive from organization_id
```

### Resource Ownership Model

When creating a Provider, user chooses ownership:

```
┌─────────────────────────────────────────────────────────────────┐
│                 Create Provider UI                              │
│                                                                 │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │ Provider Name: [My OpenAI Key        ]                   │   │
│  │                                                          │   │
│  │ API Key:       [sk-xxxxxxxxxxxxx     ]                   │   │
│  │                                                          │   │
│  │ Ownership:                                               │   │
│  │   ○ Personal (only I can use, deleted when I leave)      │   │
│  │   ● Organization (team shared, persists after I leave)   │   │
│  │                                                          │   │
│  │ [Create]                                                  │   │
│  └─────────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────┘
```

### Implementation

#### Encryption Service

```rust
pub struct EncryptionService {
    master_key: Secret<[u8; 32]>,  // From env or KMS
}

impl EncryptionService {
    /// Encrypt Provider API Key
    pub async fn encrypt_provider_key(
        &self,
        pool: &DbPool,
        org_id: Option<&str>,
        api_key: &str,
    ) -> Result<EncryptedApiKey, Error> {
        let dek = match org_id {
            Some(org) => self.get_or_create_org_dek(pool, org).await?,
            None => self.get_platform_default_dek(),
        };

        self.encrypt_with_dek(&dek, api_key)
    }

    /// Decrypt Provider API Key
    pub async fn decrypt_provider_key(
        &self,
        pool: &DbPool,
        org_id: Option<&str>,
        encrypted: &EncryptedApiKey,
    ) -> Result<Secret<String>, Error> {
        let dek = match org_id {
            Some(org) => self.get_org_dek(pool, org).await?,
            None => self.get_platform_default_dek(),
        };

        self.decrypt_with_dek(&dek, encrypted)
    }
}
```

#### Create Provider

```rust
pub struct CreateProviderInput {
    pub name: String,
    pub api_key: String,
    pub provider_type: String,
    pub ownership: Ownership,
}

pub enum Ownership {
    Personal,      // owner_type='user', owner_id=user_id
    Organization,  // owner_type='organization', owner_id=org_id
}

async fn create_provider(
    &self,
    user_id: &str,
    org_id: Option<&str>,
    input: CreateProviderInput,
) -> Result<Provider> {
    // 1. Determine ownership
    let (owner_id, owner_type) = match input.ownership {
        Ownership::Personal => (user_id.to_string(), "user"),
        Ownership::Organization => {
            let org = org_id.ok_or(Error::NotInOrganization)?;
            (org.to_string(), "organization")
        }
    };

    // 2. Encrypt API Key (always use org DEK if available)
    let encrypted = self.encryption
        .encrypt_provider_key(&self.pool, org_id, &input.api_key)
        .await?;

    // 3. Create Provider
    let provider = ProviderChangeset::new()
        .name(input.name)
        .owner_id(&owner_id)
        .owner_type(owner_type)
        .organization_id(org_id.map(String::from))
        .api_key_encrypted(encrypted.encrypted)
        .api_key_nonce(encrypted.nonce);

    self.store.create_provider(provider).await
}
```

#### Forward Request (Decrypt)

```rust
async fn forward_to_provider(&self, ctx: &PipelineContext) -> Result<Response> {
    let provider = &ctx.provider;

    // Decrypt API Key (brief exposure)
    let api_key = self.encryption
        .decrypt_provider_key(
            &self.pool,
            provider.organization_id.as_deref(),
            &EncryptedApiKey {
                encrypted: provider.api_key_encrypted.clone().unwrap(),
                nonce: provider.api_key_nonce.clone().unwrap(),
            },
        )
        .await?;

    // Build request with decrypted key
    let mut req = build_upstream_request(ctx);
    req.headers_mut().insert(
        "Authorization",
        format!("Bearer {}", api_key.expose_secret()).parse()?,
    );
    // api_key auto-zeroizes when dropped

    self.http_client.request(req).await
}
```

### User Departure Handling

```rust
pub enum DepartureAction {
    /// Delete all personal resources
    DeletePersonal,
    /// Transfer personal resources to another user
    TransferTo(String),
    /// Convert personal resources to organization resources
    ConvertToOrg,
}

async fn handle_user_departure(
    &self,
    user_id: &str,
    org_id: &str,
    action: DepartureAction,
) -> Result<()> {
    match action {
        DepartureAction::DeletePersonal => {
            // Delete owner_type='user' AND owner_id=user_id
            sqlx::query("DELETE FROM model_providers WHERE owner_type = 'user' AND owner_id = $1")
                .bind(user_id)
                .execute(&self.pool)
                .await?;
        }

        DepartureAction::TransferTo(new_owner) => {
            sqlx::query("UPDATE model_providers SET owner_id = $1 WHERE owner_type = 'user' AND owner_id = $2")
                .bind(&new_owner)
                .bind(user_id)
                .execute(&self.pool)
                .await?;
        }

        DepartureAction::ConvertToOrg => {
            // Convert to organization ownership
            // No re-encryption needed (already using org DEK)
            sqlx::query(
                "UPDATE model_providers SET owner_type = 'organization', owner_id = $1
                 WHERE owner_type = 'user' AND owner_id = $2"
            )
            .bind(org_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        }
    }

    // Organization resources (owner_type='organization') are unaffected
    Ok(())
}
```

### Key Rotation

```rust
async fn rotate_org_dek(&self, org_id: &str) -> Result<()> {
    // 1. Get old DEK
    let old_dek = self.get_org_dek(org_id).await?;

    // 2. Generate new DEK
    let new_dek = self.generate_dek()?;

    // 3. Re-encrypt all providers in this org
    let providers = sqlx::query_as::<_, Provider>(
        "SELECT * FROM model_providers WHERE organization_id = $1 AND api_key_encrypted IS NOT NULL"
    )
    .bind(org_id)
    .fetch_all(&self.pool)
    .await?;

    for provider in providers {
        // Decrypt with old, encrypt with new
        let api_key = self.decrypt_with_dek(&old_dek, &provider.encrypted_key())?;
        let new_encrypted = self.encrypt_with_dek(&new_dek, api_key.expose_secret())?;

        sqlx::query(
            "UPDATE model_providers SET api_key_encrypted = $1, api_key_nonce = $2 WHERE id = $3"
        )
        .bind(&new_encrypted.encrypted)
        .bind(&new_encrypted.nonce)
        .bind(&provider.id)
        .execute(&self.pool)
        .await?;
    }

    // 4. Save new DEK
    self.save_org_dek(org_id, &new_dek).await?;

    Ok(())
}
```

### Configuration

```toml
# config/orthic.yaml

[security.encryption]
# Master key source
master_key_source = "env"  # env | aws_kms | gcp_kms | vault

# Environment variable name (when master_key_source = "env")
master_key_env = "ENCRYPTION_MASTER_KEY"

# Key rotation
auto_rotate = false
rotation_interval_days = 90
```

### Security Guarantees

| Threat | Mitigation |
|--------|------------|
| Database breach | API Keys encrypted with AES-256-GCM |
| Memory inspection | `secrecy` crate + zeroize on drop |
| Cross-tenant access | DEK per organization, cannot decrypt other orgs |
| User departure | Clear ownership model, no key dependency |
| Master key compromise | Use KMS/HSM in production |

### Why This Design?

| Aspect | Complex (rejected) | Simple (chosen) |
|--------|-------------------|-----------------|
| DEK count | User + Team + Org | Org only |
| Lookup logic | Inheritance chain | Direct via org_id |
| Departure handling | Complex (key ownership) | Simple (resource transfer) |
| Mental model | Heavy | Light |
| Ownership choice | Ambiguous | Clear (personal/org) |
