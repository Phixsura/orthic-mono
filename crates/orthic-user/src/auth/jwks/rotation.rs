//! Key rotation service for automatic JWT key management.

use std::sync::Arc;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Utc};
use jsonwebtoken::Algorithm;
use orthic_telemetry::{error_, info_};
use rsa::pkcs8::DecodePublicKey;
use rsa::traits::PublicKeyParts;
use rsa::RsaPublicKey;
use tokio::sync::RwLock;
use tokio::time;

use super::{Jwk, Jwks, JwksError, KeyPair, KeyRotationConfig};

/// Internal key storage.
#[derive(Debug)]
struct KeyStore {
    /// The currently active key (used for signing new tokens).
    active_key: KeyPair,

    /// Previous keys still within grace period (can verify old tokens).
    previous_keys: Vec<KeyPair>,
}

/// Key rotation service that manages key lifecycle.
///
/// This service:
/// - Generates new keys periodically
/// - Maintains active and previous keys
/// - Provides JWKS endpoint with all valid public keys
/// - Automatically cleans up expired keys
///
/// # Example
///
/// ```ignore
/// use std::sync::Arc;
///
/// let config = KeyRotationConfig::default();
/// let service = Arc::new(KeyRotationService::new(config)?);
///
/// // Start automatic rotation
/// service.clone().start_rotation_task();
///
/// // Get current key for signing
/// let key = service.get_active_key().await;
///
/// // Get JWKS for public key distribution
/// let jwks = service.get_jwks().await?;
/// ```
pub struct KeyRotationService {
    /// Internal key store (protected by RwLock for concurrent access).
    store: Arc<RwLock<KeyStore>>,

    /// Rotation configuration.
    config: KeyRotationConfig,

    /// RSA key size in bits (default: 2048).
    key_bits: usize,
}

impl KeyRotationService {
    /// Default RSA key size in bits.
    pub const DEFAULT_KEY_BITS: usize = 2048;

    /// Create a new key rotation service with default key size (2048 bits).
    ///
    /// This generates an initial key pair but does not start automatic rotation.
    /// Call `start_rotation_task()` to enable automatic rotation.
    pub fn new(config: KeyRotationConfig) -> Result<Self, JwksError> {
        Self::with_key_bits(config, Self::DEFAULT_KEY_BITS)
    }

    /// Create a new key rotation service with custom key size.
    ///
    /// # Arguments
    /// * `config` - Key rotation configuration
    /// * `key_bits` - RSA key size in bits (recommended: 2048 or 4096)
    pub fn with_key_bits(config: KeyRotationConfig, key_bits: usize) -> Result<Self, JwksError> {
        let now = Utc::now();
        let expires_at = now + config.rotation_interval + config.grace_period;

        let active_key = KeyPair::generate_rsa(Self::generate_kid(), now, expires_at, key_bits)?;

        let store = KeyStore {
            active_key,
            previous_keys: Vec::new(),
        };

        Ok(Self {
            store: Arc::new(RwLock::new(store)),
            config,
            key_bits,
        })
    }

    /// Create a service with a specific initial key (for testing).
    #[cfg(test)]
    pub fn with_key(config: KeyRotationConfig, key: KeyPair) -> Self {
        let store = KeyStore {
            active_key: key,
            previous_keys: Vec::new(),
        };

        Self {
            store: Arc::new(RwLock::new(store)),
            config,
            key_bits: Self::DEFAULT_KEY_BITS,
        }
    }

    /// Add a previous key for testing purposes.
    #[cfg(test)]
    pub async fn add_previous_key_for_testing(&self, key: KeyPair) {
        let mut store = self.store.write().await;
        store.previous_keys.push(key);
    }

    /// Replace active key and move old to previous (for testing).
    #[cfg(test)]
    pub async fn simulate_rotation_for_testing(&self, new_key: KeyPair) {
        let mut store = self.store.write().await;
        let old_key = std::mem::replace(&mut store.active_key, new_key);
        store.previous_keys.push(old_key);
    }

    /// Start automatic key rotation background task with shutdown support.
    ///
    /// This spawns a tokio task that:
    /// - Rotates keys at the configured interval
    /// - Cleans up expired keys
    /// - Logs rotation events
    /// - Stops when the shutdown receiver signals
    ///
    /// Returns the JoinHandle for awaiting on shutdown.
    pub fn start_rotation_task(
        self: Arc<Self>,
        mut shutdown: tokio::sync::watch::Receiver<bool>,
    ) -> tokio::task::JoinHandle<()> {
        let interval_secs = self.config.rotation_interval.num_seconds() as u64;
        let rotation_days = self.config.rotation_interval.num_days();
        let grace_days = self.config.grace_period.num_days();

        let service = Arc::clone(&self);
        let handle = tokio::spawn(async move {
            let mut interval = time::interval(time::Duration::from_secs(interval_secs));
            interval.tick().await; // Skip first tick (immediate)

            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        match service.rotate_keys().await {
                            Ok(kid) => {
                                info_!("Successfully rotated keys, new active key: {}", kid);
                            }
                            Err(e) => {
                                error_!("Failed to rotate keys: {}", e);
                            }
                        }

                        // Also clean up expired keys
                        if let Err(e) = service.cleanup_expired_keys().await {
                            error_!("Failed to cleanup expired keys: {}", e);
                        }
                    }
                    _ = shutdown.changed() => {
                        info_!("Key rotation task shutting down");
                        break;
                    }
                }
            }
        });

        info_!(
            "Started key rotation task (interval: {} days, grace period: {} days)",
            rotation_days,
            grace_days
        );

        handle
    }

    /// Manually trigger key rotation.
    ///
    /// This is called automatically by `start_rotation_task()`, but can also
    /// be called manually for testing or administrative purposes.
    pub async fn rotate_keys(&self) -> Result<String, JwksError> {
        let mut store = self.store.write().await;

        let now = Utc::now();
        let expires_at = now + self.config.rotation_interval + self.config.grace_period;

        // Generate new key
        let new_key = KeyPair::generate_rsa(Self::generate_kid(), now, expires_at, self.key_bits)?;

        let new_kid = new_key.kid.clone();

        // Move current active key to previous_keys
        let old_key = std::mem::replace(&mut store.active_key, new_key);
        store.previous_keys.push(old_key);

        info_!(
            "Rotated to new key: {} (previous keys: {})",
            new_kid,
            store.previous_keys.len()
        );

        Ok(new_kid)
    }

    /// Clean up expired keys from previous_keys.
    pub async fn cleanup_expired_keys(&self) -> Result<usize, JwksError> {
        let mut store = self.store.write().await;

        let before = store.previous_keys.len();
        store.previous_keys.retain(|key| !key.is_expired());
        let removed = before - store.previous_keys.len();

        if removed > 0 {
            info_!("Cleaned up {} expired keys", removed);
        }

        Ok(removed)
    }

    /// Get the current active key for signing new tokens.
    pub async fn get_active_key(&self) -> KeyPair {
        let store = self.store.read().await;
        store.active_key.clone()
    }

    /// Get a specific key by kid (for verification).
    pub async fn get_key_by_kid(&self, kid: &str) -> Option<KeyPair> {
        let store = self.store.read().await;

        if store.active_key.kid == kid {
            return Some(store.active_key.clone());
        }

        store
            .previous_keys
            .iter()
            .find(|key| key.kid == kid)
            .cloned()
    }

    /// Get JWKS containing all valid public keys.
    ///
    /// This includes:
    /// - The active key
    /// - All previous keys within grace period
    pub async fn get_jwks(&self) -> Result<Jwks, JwksError> {
        let store = self.store.read().await;

        let mut jwks = Jwks::new();

        // Add active key
        jwks = jwks.add_key(Self::key_pair_to_jwk(&store.active_key)?);

        // Add previous keys (not expired)
        for key in &store.previous_keys {
            if !key.is_expired() {
                jwks = jwks.add_key(Self::key_pair_to_jwk(key)?);
            }
        }

        Ok(jwks)
    }

    /// Get key statistics (for monitoring/debugging).
    pub async fn get_stats(&self) -> KeyRotationStats {
        let store = self.store.read().await;

        KeyRotationStats {
            active_key_kid: store.active_key.kid.clone(),
            active_key_created_at: store.active_key.created_at,
            active_key_expires_at: store.active_key.expires_at,
            previous_keys_count: store.previous_keys.len(),
            total_keys: 1 + store.previous_keys.len(),
        }
    }

    // Helper methods

    fn generate_kid() -> String {
        format!("key_{}", uuid::Uuid::new_v4())
    }

    fn key_pair_to_jwk(key: &KeyPair) -> Result<Jwk, JwksError> {
        // Parse the public key PEM
        let public_key = RsaPublicKey::from_public_key_pem(&key.public_key_pem)
            .map_err(|e| JwksError::ParseError(format!("Failed to parse public key: {}", e)))?;

        // Extract modulus and exponent
        let n = public_key.n();
        let e = public_key.e();

        // Convert to base64url (RFC 7517 format)
        let n_bytes = n.to_bytes_be();
        let e_bytes = e.to_bytes_be();

        let n_base64 = URL_SAFE_NO_PAD.encode(&n_bytes);
        let e_base64 = URL_SAFE_NO_PAD.encode(&e_bytes);

        Ok(Jwk {
            kty: match key.algorithm {
                Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 => "RSA".to_string(),
                Algorithm::ES256 | Algorithm::ES384 => "EC".to_string(),
                _ => "oct".to_string(),
            },
            use_: Some("sig".to_string()),
            alg: Some(format!("{:?}", key.algorithm)),
            kid: Some(key.kid.clone()),
            n: Some(n_base64),
            e: Some(e_base64),
            key_ops: None,
            crv: None,
            x: None,
            y: None,
        })
    }
}

/// Statistics about the key rotation service.
#[derive(Debug, Clone)]
pub struct KeyRotationStats {
    /// Current active key ID.
    pub active_key_kid: String,

    /// When the active key was created.
    pub active_key_created_at: DateTime<Utc>,

    /// When the active key expires.
    pub active_key_expires_at: DateTime<Utc>,

    /// Number of previous keys in grace period.
    pub previous_keys_count: usize,

    /// Total number of keys (active + previous).
    pub total_keys: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[tokio::test]
    async fn test_key_rotation_service_creation() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key = KeyPair::new_rsa_for_testing("initial-key".to_string(), now, expires_at).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key);

        let active_key = service.get_active_key().await;
        assert_eq!(active_key.kid, "initial-key");
    }

    #[tokio::test]
    async fn test_manual_key_rotation() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let initial_key =
            KeyPair::new_rsa_for_testing("key-1".to_string(), now, expires_at).unwrap();

        let config = KeyRotationConfig {
            rotation_interval: Duration::days(1),
            grace_period: Duration::days(1),
            algorithm: Algorithm::RS256,
        };

        let service = KeyRotationService::with_key(config.clone(), initial_key);

        // Check initial state
        let stats = service.get_stats().await;
        assert_eq!(stats.active_key_kid, "key-1");
        assert_eq!(stats.previous_keys_count, 0);
        assert_eq!(stats.total_keys, 1);

        // Create a new key manually for rotation
        let new_key = KeyPair::new_rsa_for_testing(
            "key-2".to_string(),
            Utc::now(),
            Utc::now() + config.rotation_interval + config.grace_period,
        )
        .unwrap();

        // Simulate rotation by replacing active key
        service.simulate_rotation_for_testing(new_key).await;

        // Verify rotation
        let stats = service.get_stats().await;
        assert_eq!(stats.active_key_kid, "key-2");
        assert_eq!(stats.previous_keys_count, 1);
        assert_eq!(stats.total_keys, 2);
    }

    #[tokio::test]
    async fn test_get_key_by_kid() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key1 = KeyPair::new_rsa_for_testing("key-1".to_string(), now, expires_at).unwrap();

        let key2 = KeyPair::new_rsa_for_testing("key-2".to_string(), now, expires_at).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key1);

        // Add previous key
        service.add_previous_key_for_testing(key2).await;

        // Get active key
        let found_key1 = service.get_key_by_kid("key-1").await;
        assert!(found_key1.is_some());
        assert_eq!(found_key1.unwrap().kid, "key-1");

        // Get previous key
        let found_key2 = service.get_key_by_kid("key-2").await;
        assert!(found_key2.is_some());
        assert_eq!(found_key2.unwrap().kid, "key-2");

        // Non-existent key
        let not_found = service.get_key_by_kid("key-999").await;
        assert!(not_found.is_none());
    }

    #[tokio::test]
    async fn test_get_jwks_includes_all_valid_keys() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let active_key =
            KeyPair::new_rsa_for_testing("active-key".to_string(), now, expires_at).unwrap();

        let previous_key = KeyPair::new_rsa_for_testing(
            "previous-key".to_string(),
            now - Duration::days(32),
            now + Duration::days(5), // Still valid
        )
        .unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, active_key);

        // Add previous key
        service.add_previous_key_for_testing(previous_key).await;

        // Get JWKS
        let jwks = service.get_jwks().await.unwrap();

        // Should contain both keys
        assert_eq!(jwks.len(), 2);
        assert!(jwks
            .keys
            .iter()
            .any(|k| k.kid == Some("active-key".to_string())));
        assert!(jwks
            .keys
            .iter()
            .any(|k| k.kid == Some("previous-key".to_string())));
    }

    #[tokio::test]
    async fn test_cleanup_expired_keys() {
        let now = Utc::now();

        let active_key =
            KeyPair::new_rsa_for_testing("active".to_string(), now, now + Duration::days(37))
                .unwrap();

        let valid_previous_key = KeyPair::new_rsa_for_testing(
            "valid-prev".to_string(),
            now - Duration::days(5),
            now + Duration::days(32), // Still valid
        )
        .unwrap();

        let expired_key = KeyPair::new_rsa_for_testing(
            "expired".to_string(),
            now - Duration::days(40),
            now - Duration::days(3), // Expired
        )
        .unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, active_key);

        // Add both previous keys
        service
            .add_previous_key_for_testing(valid_previous_key)
            .await;
        service.add_previous_key_for_testing(expired_key).await;

        // Verify initial state
        let stats_before = service.get_stats().await;
        assert_eq!(stats_before.previous_keys_count, 2);

        // Cleanup
        let removed = service.cleanup_expired_keys().await.unwrap();
        assert_eq!(removed, 1);

        // Verify after cleanup
        let stats_after = service.get_stats().await;
        assert_eq!(stats_after.previous_keys_count, 1);

        // Verify only valid key remains
        let remaining_key = service.get_key_by_kid("valid-prev").await;
        assert!(remaining_key.is_some());

        let expired_key_lookup = service.get_key_by_kid("expired").await;
        assert!(expired_key_lookup.is_none());
    }

    #[tokio::test]
    async fn test_jwks_excludes_expired_keys() {
        let now = Utc::now();

        let active_key =
            KeyPair::new_rsa_for_testing("active".to_string(), now, now + Duration::days(37))
                .unwrap();

        let expired_key = KeyPair::new_rsa_for_testing(
            "expired".to_string(),
            now - Duration::days(40),
            now - Duration::days(1), // Expired
        )
        .unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, active_key);

        // Add expired key
        service.add_previous_key_for_testing(expired_key).await;

        // Get JWKS
        let jwks = service.get_jwks().await.unwrap();

        // Should only contain active key (expired key excluded)
        assert_eq!(jwks.len(), 1);
        assert_eq!(jwks.keys[0].kid, Some("active".to_string()));
    }

    #[tokio::test]
    async fn test_key_rotation_stats() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key = KeyPair::new_rsa_for_testing("stats-key".to_string(), now, expires_at).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key);

        let stats = service.get_stats().await;

        assert_eq!(stats.active_key_kid, "stats-key");
        assert_eq!(stats.previous_keys_count, 0);
        assert_eq!(stats.total_keys, 1);
        assert!(stats.active_key_created_at <= now);
        assert!(stats.active_key_expires_at > now);
    }

    #[tokio::test]
    async fn test_multiple_key_rotation_cycles() {
        let config = KeyRotationConfig {
            rotation_interval: Duration::days(1),
            grace_period: Duration::days(1),
            algorithm: Algorithm::RS256,
        };

        let now = Utc::now();

        // Create initial key
        let key1 = KeyPair::new_rsa_for_testing(
            "key-1".to_string(),
            now,
            now + config.rotation_interval + config.grace_period,
        )
        .unwrap();

        let service = KeyRotationService::with_key(config.clone(), key1);

        // First rotation
        let key2 = KeyPair::new_rsa_for_testing(
            "key-2".to_string(),
            now,
            now + config.rotation_interval + config.grace_period,
        )
        .unwrap();

        service.simulate_rotation_for_testing(key2).await;

        let stats1 = service.get_stats().await;
        assert_eq!(stats1.active_key_kid, "key-2");
        assert_eq!(stats1.previous_keys_count, 1);

        // Second rotation
        let key3 = KeyPair::new_rsa_for_testing(
            "key-3".to_string(),
            now,
            now + config.rotation_interval + config.grace_period,
        )
        .unwrap();

        service.simulate_rotation_for_testing(key3).await;

        let stats2 = service.get_stats().await;
        assert_eq!(stats2.active_key_kid, "key-3");
        assert_eq!(stats2.previous_keys_count, 2);

        // JWKS should contain all 3 keys
        let jwks = service.get_jwks().await.unwrap();
        assert_eq!(jwks.len(), 3);
    }

    #[tokio::test]
    async fn test_jwks_serialization_from_rotation_service() {
        let now = Utc::now();
        let expires_at = now + Duration::days(37);

        let key =
            KeyPair::new_rsa_for_testing("serialize-test".to_string(), now, expires_at).unwrap();

        let config = KeyRotationConfig::default();
        let service = KeyRotationService::with_key(config, key);

        let jwks = service.get_jwks().await.unwrap();
        let json = serde_json::to_string(&jwks).unwrap();

        // Verify JSON structure
        assert!(json.contains("\"keys\""));
        assert!(json.contains("\"kty\":\"RSA\""));
        assert!(json.contains("\"use\":\"sig\""));
        assert!(json.contains("\"kid\":\"serialize-test\""));
    }
}
