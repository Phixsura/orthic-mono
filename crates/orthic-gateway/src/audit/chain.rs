//! Tamper-evident audit log chain hashing.
//!
//! Each audit entry's SHA-256 hash incorporates the previous entry's hash,
//! forming an append-only chain per workspace. Any modification to a past
//! entry breaks the chain, making tampering detectable.

use super::AuditEvent;
use dashmap::DashMap;
use sha2::{Digest, Sha256};
use std::time::SystemTime;

/// All-zeros hash used as the `previous_hash` for the first entry in a chain.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Maintains per-workspace chain state and computes tamper-evident hashes.
pub struct AuditChainHasher {
    last_hashes: DashMap<String, String>,
}

/// Flat representation of a chain entry used for verification.
#[derive(Debug, Clone)]
pub struct AuditChainEntry {
    pub hash: String,
    pub previous_hash: String,
    pub workspace_id: String,
    pub route_id: String,
    pub api_key_id: String,
    pub request_id: String,
    pub logid: String,
    pub prompt_hash: String,
    pub response_hash: String,
    pub timestamp_nanos: u128,
}

/// Result of verifying a chain of audit entries.
#[derive(Debug, Clone)]
pub struct ChainVerifyResult {
    pub valid: bool,
    pub verified_count: usize,
    pub first_invalid_index: Option<usize>,
    pub error: Option<String>,
}

impl AuditChainHasher {
    pub fn new() -> Self {
        Self {
            last_hashes: DashMap::new(),
        }
    }

    /// Compute the chain hash for a new event and advance the workspace chain.
    ///
    /// Returns `(chain_hash, previous_hash)` so the caller can persist both.
    pub fn compute_hash(&self, event: &AuditEvent) -> (String, String) {
        let workspace_id = event.workspace_id.as_deref().unwrap_or("");

        let previous_hash = self
            .last_hashes
            .get(workspace_id)
            .map(|v| v.clone())
            .unwrap_or_else(|| GENESIS_HASH.to_string());

        let hash = Self::hash_event(event, &previous_hash);

        self.last_hashes
            .insert(workspace_id.to_string(), hash.clone());

        (hash, previous_hash)
    }

    /// Verify an ordered chain of entries.
    ///
    /// Entries must be sorted by creation order (oldest first).
    /// The first entry's `previous_hash` must equal `GENESIS_HASH`.
    pub fn verify_chain(entries: &[AuditChainEntry]) -> ChainVerifyResult {
        if entries.is_empty() {
            return ChainVerifyResult {
                valid: true,
                verified_count: 0,
                first_invalid_index: None,
                error: None,
            };
        }

        // First entry must reference genesis
        if entries[0].previous_hash != GENESIS_HASH {
            return ChainVerifyResult {
                valid: false,
                verified_count: 0,
                first_invalid_index: Some(0),
                error: Some("first entry does not reference genesis hash".to_string()),
            };
        }

        for (i, entry) in entries.iter().enumerate() {
            // Recompute hash from the entry's fields
            let recomputed = Self::hash_entry(entry);
            if recomputed != entry.hash {
                return ChainVerifyResult {
                    valid: false,
                    verified_count: i,
                    first_invalid_index: Some(i),
                    error: Some(format!("hash mismatch at index {i}")),
                };
            }

            // Verify linkage: entry[i].previous_hash == entry[i-1].hash
            if i > 0 && entry.previous_hash != entries[i - 1].hash {
                return ChainVerifyResult {
                    valid: false,
                    verified_count: i,
                    first_invalid_index: Some(i),
                    error: Some(format!("chain link broken at index {i}")),
                };
            }
        }

        ChainVerifyResult {
            valid: true,
            verified_count: entries.len(),
            first_invalid_index: None,
            error: None,
        }
    }

    // -- private helpers ----------------------------------------------------

    /// Build a SHA-256 digest from an `AuditEvent` and the previous hash.
    fn hash_event(event: &AuditEvent, previous_hash: &str) -> String {
        let timestamp_nanos = event
            .timestamp
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        let prompt_hash = Self::content_hash(event.prompt_content.as_deref());
        let response_hash = Self::content_hash(event.response_content.as_deref());

        let mut hasher = Sha256::new();
        hasher.update(previous_hash.as_bytes());
        hasher.update(event.workspace_id.as_deref().unwrap_or("").as_bytes());
        hasher.update(event.route_id.as_deref().unwrap_or("").as_bytes());
        hasher.update(event.api_key_id.as_deref().unwrap_or("").as_bytes());
        hasher.update(event.logid.as_bytes());
        hasher.update(prompt_hash.as_bytes());
        hasher.update(response_hash.as_bytes());
        hasher.update(timestamp_nanos.to_le_bytes());

        hex::encode(hasher.finalize())
    }

    /// Build a SHA-256 digest from a flat `AuditChainEntry`.
    fn hash_entry(entry: &AuditChainEntry) -> String {
        let mut hasher = Sha256::new();
        hasher.update(entry.previous_hash.as_bytes());
        hasher.update(entry.workspace_id.as_bytes());
        hasher.update(entry.route_id.as_bytes());
        hasher.update(entry.api_key_id.as_bytes());
        hasher.update(entry.logid.as_bytes());
        hasher.update(entry.prompt_hash.as_bytes());
        hasher.update(entry.response_hash.as_bytes());
        hasher.update(entry.timestamp_nanos.to_le_bytes());

        hex::encode(hasher.finalize())
    }

    /// SHA-256 of content, or the empty-string hash for `None`.
    fn content_hash(content: Option<&str>) -> String {
        let mut h = Sha256::new();
        h.update(content.unwrap_or("").as_bytes());
        hex::encode(h.finalize())
    }
}

impl Default for AuditChainHasher {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::EventType;
    use std::time::{Duration, SystemTime};

    /// Helper: build an AuditEvent with the given workspace and logid.
    fn make_event(workspace_id: &str, logid: &str) -> AuditEvent {
        let mut event = AuditEvent::new(EventType::Response, logid.to_string());
        event.workspace_id = Some(workspace_id.to_string());
        event.route_id = Some("rt_test".to_string());
        event.api_key_id = Some("ak_test".to_string());
        event.prompt_content = Some("hello".to_string());
        event.response_content = Some("world".to_string());
        event
    }

    /// Convert an AuditEvent + hash pair into an AuditChainEntry for verification.
    fn event_to_chain_entry(
        event: &AuditEvent,
        hash: &str,
        previous_hash: &str,
    ) -> AuditChainEntry {
        let timestamp_nanos = event
            .timestamp
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        AuditChainEntry {
            hash: hash.to_string(),
            previous_hash: previous_hash.to_string(),
            workspace_id: event.workspace_id.clone().unwrap_or_default(),
            route_id: event.route_id.clone().unwrap_or_default(),
            api_key_id: event.api_key_id.clone().unwrap_or_default(),
            request_id: String::new(),
            logid: event.logid.clone(),
            prompt_hash: AuditChainHasher::content_hash(event.prompt_content.as_deref()),
            response_hash: AuditChainHasher::content_hash(event.response_content.as_deref()),
            timestamp_nanos,
        }
    }

    #[test]
    fn test_genesis_hash() {
        let hasher = AuditChainHasher::new();
        let event = make_event("ws_1", "log_first");
        let (hash, prev) = hasher.compute_hash(&event);

        assert_eq!(prev, GENESIS_HASH, "first entry must chain from genesis");
        assert_eq!(hash.len(), 64, "SHA-256 hex is 64 chars");
    }

    #[test]
    fn test_chain_continuation() {
        let hasher = AuditChainHasher::new();

        let e1 = make_event("ws_1", "log_1");
        let (h1, prev1) = hasher.compute_hash(&e1);
        assert_eq!(prev1, GENESIS_HASH);

        let e2 = make_event("ws_1", "log_2");
        let (h2, prev2) = hasher.compute_hash(&e2);
        assert_eq!(prev2, h1, "second entry chains to first");
        assert_ne!(h1, h2, "different events produce different hashes");
    }

    #[test]
    fn test_chain_verification_valid() {
        let hasher = AuditChainHasher::new();

        let e1 = make_event("ws_1", "log_1");
        let (h1, p1) = hasher.compute_hash(&e1);

        let e2 = make_event("ws_1", "log_2");
        let (h2, p2) = hasher.compute_hash(&e2);

        let entries = vec![
            event_to_chain_entry(&e1, &h1, &p1),
            event_to_chain_entry(&e2, &h2, &p2),
        ];

        let result = AuditChainHasher::verify_chain(&entries);
        assert!(result.valid);
        assert_eq!(result.verified_count, 2);
        assert!(result.first_invalid_index.is_none());
        assert!(result.error.is_none());
    }

    #[test]
    fn test_chain_verification_tampered() {
        let hasher = AuditChainHasher::new();

        let e1 = make_event("ws_1", "log_1");
        let (h1, p1) = hasher.compute_hash(&e1);

        let e2 = make_event("ws_1", "log_2");
        let (h2, p2) = hasher.compute_hash(&e2);

        let mut entries = vec![
            event_to_chain_entry(&e1, &h1, &p1),
            event_to_chain_entry(&e2, &h2, &p2),
        ];

        // Tamper with the first entry's content
        entries[0].prompt_hash = AuditChainHasher::content_hash(Some("tampered"));

        let result = AuditChainHasher::verify_chain(&entries);
        assert!(!result.valid);
        assert_eq!(result.first_invalid_index, Some(0));
    }

    #[test]
    fn test_chain_verification_gap() {
        let hasher = AuditChainHasher::new();

        let e1 = make_event("ws_1", "log_1");
        let (h1, p1) = hasher.compute_hash(&e1);

        let _e2 = make_event("ws_1", "log_2");
        let _ = hasher.compute_hash(&_e2); // advance chain but skip in entries

        let e3 = make_event("ws_1", "log_3");
        let (h3, p3) = hasher.compute_hash(&e3);

        // Omit e2 -- e3's previous_hash points to e2's hash, not e1's
        let entries = vec![
            event_to_chain_entry(&e1, &h1, &p1),
            event_to_chain_entry(&e3, &h3, &p3),
        ];

        let result = AuditChainHasher::verify_chain(&entries);
        assert!(!result.valid);
        assert_eq!(result.first_invalid_index, Some(1));
        assert!(
            result
                .error
                .as_deref()
                .unwrap_or("")
                .contains("chain link broken"),
            "expected broken-link error, got: {:?}",
            result.error,
        );
    }

    #[test]
    fn test_per_workspace_chains() {
        let hasher = AuditChainHasher::new();

        let e_a = make_event("ws_a", "log_a1");
        let (h_a, prev_a) = hasher.compute_hash(&e_a);
        assert_eq!(prev_a, GENESIS_HASH);

        let e_b = make_event("ws_b", "log_b1");
        let (h_b, prev_b) = hasher.compute_hash(&e_b);
        assert_eq!(prev_b, GENESIS_HASH, "workspace B starts its own chain");

        // Second event in workspace A chains from A's first, not B's
        let e_a2 = make_event("ws_a", "log_a2");
        let (_h_a2, prev_a2) = hasher.compute_hash(&e_a2);
        assert_eq!(prev_a2, h_a);

        // Workspace B is unaffected
        let e_b2 = make_event("ws_b", "log_b2");
        let (_h_b2, prev_b2) = hasher.compute_hash(&e_b2);
        assert_eq!(prev_b2, h_b);
    }

    #[test]
    fn test_hash_determinism() {
        // Two events with identical fields and the same timestamp must hash the same.
        let ts = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut e1 = make_event("ws_1", "log_det");
        e1.timestamp = ts;

        let mut e2 = make_event("ws_1", "log_det");
        e2.timestamp = ts;

        let hasher1 = AuditChainHasher::new();
        let hasher2 = AuditChainHasher::new();

        let (h1, _) = hasher1.compute_hash(&e1);
        let (h2, _) = hasher2.compute_hash(&e2);

        assert_eq!(h1, h2, "identical inputs must produce identical hashes");
    }

    #[test]
    fn test_empty_chain_verification() {
        let result = AuditChainHasher::verify_chain(&[]);
        assert!(result.valid);
        assert_eq!(result.verified_count, 0);
    }

    #[test]
    fn test_genesis_must_be_first() {
        // An entry whose previous_hash is not genesis must fail at index 0.
        let entry = AuditChainEntry {
            hash: "abc".to_string(),
            previous_hash: "not_genesis".to_string(),
            workspace_id: "ws_1".to_string(),
            route_id: String::new(),
            api_key_id: String::new(),
            request_id: String::new(),
            logid: "log_1".to_string(),
            prompt_hash: String::new(),
            response_hash: String::new(),
            timestamp_nanos: 0,
        };

        let result = AuditChainHasher::verify_chain(&[entry]);
        assert!(!result.valid);
        assert_eq!(result.first_invalid_index, Some(0));
        assert!(
            result.error.as_deref().unwrap_or("").contains("genesis"),
            "expected genesis error, got: {:?}",
            result.error,
        );
    }
}
