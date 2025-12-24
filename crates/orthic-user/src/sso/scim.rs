//! SCIM 2.0 (System for Cross-domain Identity Management) implementation.
//!
//! Provides automatic user provisioning from enterprise identity providers.
//!
//! # Endpoints
//!
//! - `GET /scim/v2/Users` - List users
//! - `GET /scim/v2/Users/{id}` - Get user
//! - `POST /scim/v2/Users` - Create user
//! - `PUT /scim/v2/Users/{id}` - Replace user
//! - `PATCH /scim/v2/Users/{id}` - Update user
//! - `DELETE /scim/v2/Users/{id}` - Delete user
//! - `GET /scim/v2/Groups` - List groups
//! - `GET /scim/v2/ServiceProviderConfig` - Get service provider config
//! - `GET /scim/v2/Schemas` - Get schemas
//!
//! # References
//!
//! - RFC 7643: SCIM Core Schema
//! - RFC 7644: SCIM Protocol

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================
// SCIM Core Schema Types
// ============================================================

/// SCIM resource metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimMeta {
    /// Resource type (e.g., "User", "Group").
    pub resource_type: String,

    /// Creation timestamp.
    pub created: DateTime<Utc>,

    /// Last modification timestamp.
    pub last_modified: DateTime<Utc>,

    /// Resource location (URL).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,

    /// Resource version (ETag).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// SCIM User resource.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimUser {
    /// SCIM schemas.
    pub schemas: Vec<String>,

    /// Unique identifier.
    pub id: String,

    /// External ID (from IdP).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,

    /// Username (often email).
    pub user_name: String,

    /// User's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<ScimName>,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    /// Email addresses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emails: Vec<ScimEmail>,

    /// Phone numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phone_numbers: Vec<ScimPhoneNumber>,

    /// Photos/avatars.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<ScimPhoto>,

    /// Whether the user is active.
    #[serde(default = "default_true")]
    pub active: bool,

    /// Groups the user belongs to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ScimGroupRef>,

    /// User's locale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,

    /// User's timezone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,

    /// Resource metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ScimMeta>,
}

fn default_true() -> bool {
    true
}

/// SCIM Name component.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimName {
    /// Full formatted name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatted: Option<String>,

    /// Family name (last name).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family_name: Option<String>,

    /// Given name (first name).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given_name: Option<String>,

    /// Middle name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub middle_name: Option<String>,

    /// Honorific prefix (e.g., "Dr.").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honorific_prefix: Option<String>,

    /// Honorific suffix (e.g., "Jr.").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honorific_suffix: Option<String>,
}

/// SCIM Email address.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimEmail {
    /// Email address value.
    pub value: String,

    /// Email type (e.g., "work", "home").
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub email_type: Option<String>,

    /// Whether this is the primary email.
    #[serde(default)]
    pub primary: bool,
}

/// SCIM Phone number.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimPhoneNumber {
    /// Phone number value.
    pub value: String,

    /// Phone type (e.g., "work", "mobile").
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub phone_type: Option<String>,

    /// Whether this is the primary phone.
    #[serde(default)]
    pub primary: bool,
}

/// SCIM Photo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimPhoto {
    /// Photo URL.
    pub value: String,

    /// Photo type (e.g., "photo", "thumbnail").
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub photo_type: Option<String>,

    /// Whether this is the primary photo.
    #[serde(default)]
    pub primary: bool,
}

/// SCIM Group reference (for user's groups).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimGroupRef {
    /// Group ID.
    pub value: String,

    /// Group display name.
    #[serde(rename = "$ref", skip_serializing_if = "Option::is_none")]
    pub ref_url: Option<String>,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,

    /// Membership type.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub group_type: Option<String>,
}

/// SCIM Group resource.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimGroup {
    /// SCIM schemas.
    pub schemas: Vec<String>,

    /// Unique identifier.
    pub id: String,

    /// External ID (from IdP).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,

    /// Display name.
    pub display_name: String,

    /// Group members.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<ScimMember>,

    /// Resource metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ScimMeta>,
}

/// SCIM Group member.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimMember {
    /// Member ID.
    pub value: String,

    /// Member reference URL.
    #[serde(rename = "$ref", skip_serializing_if = "Option::is_none")]
    pub ref_url: Option<String>,

    /// Member type (e.g., "User", "Group").
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub member_type: Option<String>,

    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
}

// ============================================================
// SCIM Request/Response Types
// ============================================================

/// SCIM List response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimListResponse<T> {
    /// SCIM schemas.
    pub schemas: Vec<String>,

    /// Total results (may be larger than resources returned).
    pub total_results: u64,

    /// Start index (1-based).
    pub start_index: u64,

    /// Items per page.
    pub items_per_page: u64,

    /// Resources in this page.
    #[serde(rename = "Resources")]
    pub resources: Vec<T>,
}

impl<T> ScimListResponse<T> {
    /// Create a new list response.
    pub fn new(resources: Vec<T>, total: u64, start: u64, count: u64) -> Self {
        Self {
            schemas: vec!["urn:ietf:params:scim:api:messages:2.0:ListResponse".to_string()],
            total_results: total,
            start_index: start,
            items_per_page: count,
            resources,
        }
    }
}

/// SCIM Error response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimError {
    /// SCIM schemas.
    pub schemas: Vec<String>,

    /// Error detail.
    pub detail: String,

    /// HTTP status code.
    pub status: u16,

    /// SCIM error type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scim_type: Option<String>,
}

impl ScimError {
    /// Create a new SCIM error.
    pub fn new(status: u16, detail: impl Into<String>) -> Self {
        Self {
            schemas: vec!["urn:ietf:params:scim:api:messages:2.0:Error".to_string()],
            detail: detail.into(),
            status,
            scim_type: None,
        }
    }

    /// Not found error.
    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(404, detail)
    }

    /// Bad request error.
    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(400, detail)
    }

    /// Conflict error.
    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(409, detail)
    }

    /// Internal error.
    pub fn internal(detail: impl Into<String>) -> Self {
        Self::new(500, detail)
    }

    /// Unauthorized error.
    pub fn unauthorized() -> Self {
        Self::new(401, "Unauthorized")
    }
}

/// SCIM PATCH operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimPatchRequest {
    /// SCIM schemas.
    pub schemas: Vec<String>,

    /// Operations to perform.
    #[serde(rename = "Operations")]
    pub operations: Vec<ScimPatchOp>,
}

/// SCIM PATCH operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimPatchOp {
    /// Operation type: "add", "remove", "replace".
    pub op: String,

    /// Path to the attribute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,

    /// Value to set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
}

// ============================================================
// SCIM Service Provider Config
// ============================================================

/// SCIM Service Provider Configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimServiceProviderConfig {
    /// SCIM schemas.
    pub schemas: Vec<String>,

    /// Documentation URI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documentation_uri: Option<String>,

    /// Patch support configuration.
    pub patch: ScimSupported,

    /// Bulk operations support.
    pub bulk: ScimBulkSupported,

    /// Filter support.
    pub filter: ScimFilterSupported,

    /// Change password support.
    pub change_password: ScimSupported,

    /// Sort support.
    pub sort: ScimSupported,

    /// ETag support.
    pub etag: ScimSupported,

    /// Authentication schemes.
    pub authentication_schemes: Vec<ScimAuthScheme>,

    /// Resource metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ScimMeta>,
}

/// SCIM feature support.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScimSupported {
    /// Whether the feature is supported.
    pub supported: bool,
}

/// SCIM bulk operation support.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimBulkSupported {
    /// Whether bulk operations are supported.
    pub supported: bool,

    /// Maximum operations per request.
    pub max_operations: u32,

    /// Maximum payload size.
    pub max_payload_size: u64,
}

/// SCIM filter support.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimFilterSupported {
    /// Whether filtering is supported.
    pub supported: bool,

    /// Maximum results.
    pub max_results: u32,
}

/// SCIM authentication scheme.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimAuthScheme {
    /// Authentication type.
    #[serde(rename = "type")]
    pub auth_type: String,

    /// Scheme name.
    pub name: String,

    /// Description.
    pub description: String,

    /// Spec URI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec_uri: Option<String>,

    /// Documentation URI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documentation_uri: Option<String>,

    /// Whether this is the primary scheme.
    #[serde(default)]
    pub primary: bool,
}

impl Default for ScimServiceProviderConfig {
    fn default() -> Self {
        Self {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:ServiceProviderConfig".to_string(),
            ],
            documentation_uri: None,
            patch: ScimSupported { supported: true },
            bulk: ScimBulkSupported {
                supported: false,
                max_operations: 0,
                max_payload_size: 0,
            },
            filter: ScimFilterSupported {
                supported: true,
                max_results: 200,
            },
            change_password: ScimSupported { supported: false },
            sort: ScimSupported { supported: true },
            etag: ScimSupported { supported: false },
            authentication_schemes: vec![ScimAuthScheme {
                auth_type: "oauthbearertoken".to_string(),
                name: "OAuth Bearer Token".to_string(),
                description: "Authentication using OAuth 2.0 Bearer Token".to_string(),
                spec_uri: Some("http://www.rfc-editor.org/info/rfc6750".to_string()),
                documentation_uri: None,
                primary: true,
            }],
            meta: None,
        }
    }
}

// ============================================================
// SCIM Schema Definitions
// ============================================================

/// SCIM User schema URN.
pub const SCIM_USER_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:User";

/// SCIM Group schema URN.
pub const SCIM_GROUP_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";

/// SCIM Enterprise User extension URN.
pub const SCIM_ENTERPRISE_USER_SCHEMA: &str =
    "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

// ============================================================
// Conversion Utilities
// ============================================================

impl ScimUser {
    /// Create a new SCIM user with required fields.
    pub fn new(id: String, user_name: String) -> Self {
        Self {
            schemas: vec![SCIM_USER_SCHEMA.to_string()],
            id,
            external_id: None,
            user_name,
            name: None,
            display_name: None,
            emails: Vec::new(),
            phone_numbers: Vec::new(),
            photos: Vec::new(),
            active: true,
            groups: Vec::new(),
            locale: None,
            timezone: None,
            meta: None,
        }
    }

    /// Add an email address.
    pub fn with_email(mut self, email: String, primary: bool) -> Self {
        self.emails.push(ScimEmail {
            value: email,
            email_type: Some("work".to_string()),
            primary,
        });
        self
    }

    /// Add a display name.
    pub fn with_display_name(mut self, name: String) -> Self {
        self.display_name = Some(name);
        self
    }

    /// Add name components.
    pub fn with_name(mut self, given: Option<String>, family: Option<String>) -> Self {
        let formatted = match (&given, &family) {
            (Some(g), Some(f)) => Some(format!("{} {}", g, f)),
            (Some(g), None) => Some(g.clone()),
            (None, Some(f)) => Some(f.clone()),
            _ => None,
        };

        self.name = Some(ScimName {
            formatted,
            given_name: given,
            family_name: family,
            middle_name: None,
            honorific_prefix: None,
            honorific_suffix: None,
        });
        self
    }

    /// Set active status.
    pub fn with_active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Add metadata.
    pub fn with_meta(mut self, created: DateTime<Utc>, modified: DateTime<Utc>) -> Self {
        self.meta = Some(ScimMeta {
            resource_type: "User".to_string(),
            created,
            last_modified: modified,
            location: None,
            version: None,
        });
        self
    }

    /// Get primary email.
    pub fn primary_email(&self) -> Option<&str> {
        self.emails
            .iter()
            .find(|e| e.primary)
            .or_else(|| self.emails.first())
            .map(|e| e.value.as_str())
    }
}

impl ScimGroup {
    /// Create a new SCIM group with required fields.
    pub fn new(id: String, display_name: String) -> Self {
        Self {
            schemas: vec![SCIM_GROUP_SCHEMA.to_string()],
            id,
            external_id: None,
            display_name,
            members: Vec::new(),
            meta: None,
        }
    }

    /// Add a member.
    pub fn with_member(mut self, user_id: String, display: Option<String>) -> Self {
        self.members.push(ScimMember {
            value: user_id,
            ref_url: None,
            member_type: Some("User".to_string()),
            display,
        });
        self
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scim_user_serialization() {
        let user = ScimUser::new("usr_123".to_string(), "john.doe@example.com".to_string())
            .with_email("john.doe@example.com".to_string(), true)
            .with_display_name("John Doe".to_string())
            .with_name(Some("John".to_string()), Some("Doe".to_string()));

        let json = serde_json::to_string_pretty(&user).unwrap();
        assert!(json.contains("john.doe@example.com"));
        assert!(json.contains("John Doe"));

        let parsed: ScimUser = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.user_name, "john.doe@example.com");
        assert_eq!(parsed.display_name, Some("John Doe".to_string()));
    }

    #[test]
    fn test_scim_group_serialization() {
        let group = ScimGroup::new("grp_123".to_string(), "Admins".to_string())
            .with_member("usr_456".to_string(), Some("John Doe".to_string()));

        let json = serde_json::to_string_pretty(&group).unwrap();
        assert!(json.contains("Admins"));
        assert!(json.contains("usr_456"));

        let parsed: ScimGroup = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.display_name, "Admins");
        assert_eq!(parsed.members.len(), 1);
    }

    #[test]
    fn test_scim_list_response() {
        let users = vec![
            ScimUser::new("usr_1".to_string(), "user1@example.com".to_string()),
            ScimUser::new("usr_2".to_string(), "user2@example.com".to_string()),
        ];

        let response = ScimListResponse::new(users, 100, 1, 2);

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("totalResults"));
        assert!(json.contains("Resources"));

        let parsed: ScimListResponse<ScimUser> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.total_results, 100);
        assert_eq!(parsed.resources.len(), 2);
    }

    #[test]
    fn test_scim_error() {
        let error = ScimError::not_found("User not found");
        assert_eq!(error.status, 404);

        let json = serde_json::to_string(&error).unwrap();
        assert!(json.contains("User not found"));
    }

    #[test]
    fn test_scim_patch_request() {
        let patch = ScimPatchRequest {
            schemas: vec!["urn:ietf:params:scim:api:messages:2.0:PatchOp".to_string()],
            operations: vec![
                ScimPatchOp {
                    op: "replace".to_string(),
                    path: Some("active".to_string()),
                    value: Some(serde_json::Value::Bool(false)),
                },
                ScimPatchOp {
                    op: "add".to_string(),
                    path: Some("emails".to_string()),
                    value: Some(serde_json::json!([{"value": "new@example.com"}])),
                },
            ],
        };

        let json = serde_json::to_string(&patch).unwrap();
        assert!(json.contains("replace"));
        assert!(json.contains("active"));
    }

    #[test]
    fn test_service_provider_config() {
        let config = ScimServiceProviderConfig::default();
        assert!(config.patch.supported);
        assert!(!config.bulk.supported);
        assert!(config.filter.supported);

        let json = serde_json::to_string_pretty(&config).unwrap();
        assert!(json.contains("ServiceProviderConfig"));
        assert!(json.contains("oauthbearertoken"));
    }

    #[test]
    fn test_primary_email() {
        let user = ScimUser::new("usr_1".to_string(), "user@example.com".to_string())
            .with_email("secondary@example.com".to_string(), false)
            .with_email("primary@example.com".to_string(), true);

        assert_eq!(user.primary_email(), Some("primary@example.com"));
    }
}
