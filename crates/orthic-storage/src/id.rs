//! ID generation and hashing utilities.

use sha2::{Digest, Sha256};

/// ID prefix for different entity types.
#[derive(Debug, Clone, Copy)]
pub enum IdPrefix {
    Provider,
    ProviderModel,
    ProviderKey,
    Endpoint,
    Route,
    RouteConfig,
    ApiKey,
    Organization,
    OrganizationMember,
    Team,
    TeamMember,
    Workspace,
    WorkspaceMember,
    WorkspaceInvitation,
    SsoConfig,
    Webhook,
    EncryptionKey,
    SyntheticConfig,
}

impl IdPrefix {
    fn as_str(self) -> &'static str {
        match self {
            Self::Provider => "prov_",
            Self::ProviderModel => "pm_",
            Self::ProviderKey => "pk_",
            Self::Endpoint => "ep_",
            Self::Route => "rt_",
            Self::RouteConfig => "rtc_",
            Self::ApiKey => "key_",
            Self::Organization => "org_",
            Self::OrganizationMember => "orgm_",
            Self::Team => "team_",
            Self::TeamMember => "tm_",
            Self::Workspace => "ws_",
            Self::WorkspaceMember => "wsm_",
            Self::WorkspaceInvitation => "wsi_",
            Self::SsoConfig => "sso_",
            Self::Webhook => "wh_",
            Self::EncryptionKey => "dek_",
            Self::SyntheticConfig => "stc_",
        }
    }
}

/// Lowercase alphanumeric alphabet for ID generation.
/// 36 characters (a-z, 0-9) for URL-safe, case-insensitive IDs.
const LOWERCASE_ALPHABET: [char; 36] = [
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
];

/// Generate a unique ID with the given prefix.
/// Uses 16 characters with lowercase alphanumeric (36^16 ≈ 7.9 × 10^24 combinations).
pub fn gen_id(prefix: IdPrefix) -> String {
    let id = nanoid::nanoid!(16, &LOWERCASE_ALPHABET);
    format!("{}{}", prefix.as_str(), id)
}

/// Generate a full API key (for returning to user once).
pub fn gen_api_key() -> String {
    let secret = nanoid::nanoid!(32);
    format!("sk-air-{}", secret)
}

/// Hash an API key for storage.
pub fn hash_key(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    hex::encode(hasher.finalize())
}

/// Extract prefix from API key for display.
pub fn key_prefix(key: &str) -> String {
    if key.len() > 12 {
        format!("{}...", &key[..12])
    } else {
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gen_id() {
        let id = gen_id(IdPrefix::Provider);
        assert!(id.starts_with("prov_"));
        assert_eq!(id.len(), 21); // prov_ (5) + nanoid (16)
                                  // Verify lowercase alphanumeric only
        assert!(id[5..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));

        let id = gen_id(IdPrefix::Endpoint);
        assert!(id.starts_with("ep_"));
        assert_eq!(id.len(), 19); // ep_ (3) + nanoid (16)
        assert!(id[3..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));

        let id = gen_id(IdPrefix::ApiKey);
        assert!(id.starts_with("key_"));
        assert_eq!(id.len(), 20); // key_ (4) + nanoid (16)
        assert!(id[4..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    }

    #[test]
    fn test_gen_api_key() {
        let key = gen_api_key();
        assert!(key.starts_with("sk-air-"));
        assert_eq!(key.len(), 39); // sk-air- (7) + nanoid (32)
    }

    #[test]
    fn test_hash_key() {
        let key = "sk-air-test123";
        let hash = hash_key(key);
        assert_eq!(hash.len(), 64); // SHA256 hex

        // Same input = same hash
        assert_eq!(hash, hash_key(key));
    }

    #[test]
    fn test_key_prefix() {
        let key = "sk-air-abcdefghijk";
        assert_eq!(key_prefix(key), "sk-air-abcde...");

        let short = "sk-air";
        assert_eq!(key_prefix(short), "sk-air");
    }
}
