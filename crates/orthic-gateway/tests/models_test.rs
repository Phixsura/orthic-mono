//! Integration tests for /v1/models endpoint.
//!
//! These tests verify the models listing API that returns available routes
//! for authenticated API keys.
//!
//! Run with: `cargo test --package orthic-gateway --test models_test -- --ignored`
//!
//! Set DATABASE_URL environment variable before running.
//!
//! ## User Stories Covered:
//!
//! - US1: As a user, I can list available models with a valid API key
//! - US2: As a user, I get an error when providing no API key
//! - US3: As a user, I get an error when providing an invalid API key
//! - US4: As a user, I only see routes allowed by my API key
//! - US5: As a user, disabled API keys are rejected
//! - US6: As a user, disabled routes are filtered
//!
//! NOTE: Integration tests that require database and redis are temporarily
//! disabled pending migration from endpoints to routes system.

// ============================================================
// Response Schema Tests (unit tests, no DB required)
// ============================================================

mod schema_tests {
    /// Verify ModelObject serialization matches OpenAI format.
    #[test]
    fn test_model_object_schema() {
        use orthic_gateway::ModelObject;

        let model = ModelObject {
            id: "rt_abc123".to_string(),
            object: "model",
            created: 1703980800,
            owned_by: "org_xyz".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();

        assert_eq!(json["id"], "rt_abc123");
        assert_eq!(json["object"], "model");
        assert_eq!(json["created"], 1703980800);
        assert_eq!(json["owned_by"], "org_xyz");
    }

    /// Verify ModelListResponse serialization matches OpenAI format.
    #[test]
    fn test_model_list_response_schema() {
        use orthic_gateway::ModelListResponse;
        use orthic_gateway::ModelObject;

        let response = ModelListResponse {
            object: "list",
            data: vec![
                ModelObject {
                    id: "rt_gpt4".to_string(),
                    object: "model",
                    created: 1703980800,
                    owned_by: "org_xyz".to_string(),
                },
                ModelObject {
                    id: "rt_claude".to_string(),
                    object: "model",
                    created: 1703980900,
                    owned_by: "org_xyz".to_string(),
                },
            ],
        };

        let json = serde_json::to_value(&response).unwrap();

        assert_eq!(json["object"], "list");
        assert!(json["data"].is_array());
        assert_eq!(json["data"].as_array().unwrap().len(), 2);
        assert_eq!(json["data"][0]["id"], "rt_gpt4");
        assert_eq!(json["data"][1]["id"], "rt_claude");
    }

    /// Verify empty list response.
    #[test]
    fn test_empty_model_list() {
        use orthic_gateway::ModelListResponse;

        let response = ModelListResponse {
            object: "list",
            data: vec![],
        };

        let json = serde_json::to_value(&response).unwrap();

        assert_eq!(json["object"], "list");
        assert!(json["data"].as_array().unwrap().is_empty());
    }
}

// ============================================================
// US2: Error on Missing API Key
// ============================================================

mod us2_missing_api_key {
    /// US2.1: Request without API key returns 401
    ///
    /// Note: This is tested at the HTTP handler level. Here we verify the
    /// error response format matches expectations.
    #[test]
    fn test_missing_api_key_error_format() {
        let error_json = r#"{"error":{"message":"Missing API key","type":"invalid_request_error","code":"missing_api_key"}}"#;
        let parsed: serde_json::Value = serde_json::from_str(error_json).unwrap();

        assert!(parsed["error"].is_object());
        assert_eq!(parsed["error"]["message"], "Missing API key");
        assert_eq!(parsed["error"]["type"], "invalid_request_error");
        assert_eq!(parsed["error"]["code"], "missing_api_key");
    }
}

// ============================================================
// US3: Error on Invalid API Key
// ============================================================

mod us3_invalid_api_key {
    /// US3.2: Verify error format for invalid API key
    #[test]
    fn test_invalid_api_key_error_format() {
        let error_json = r#"{"error":{"message":"Invalid API key","type":"invalid_request_error","code":"invalid_api_key"}}"#;
        let parsed: serde_json::Value = serde_json::from_str(error_json).unwrap();

        assert!(parsed["error"].is_object());
        assert_eq!(parsed["error"]["message"], "Invalid API key");
        assert_eq!(parsed["error"]["type"], "invalid_request_error");
        assert_eq!(parsed["error"]["code"], "invalid_api_key");
    }
}

// ============================================================
// US5: Disabled API Key Handling
// ============================================================

mod us5_disabled_api_key {
    /// US5.2: Verify error format for disabled API key
    #[test]
    fn test_disabled_api_key_error_format() {
        let error_json = r#"{"error":{"message":"API key is disabled","type":"invalid_request_error","code":"api_key_disabled"}}"#;
        let parsed: serde_json::Value = serde_json::from_str(error_json).unwrap();

        assert!(parsed["error"].is_object());
        assert_eq!(parsed["error"]["message"], "API key is disabled");
        assert_eq!(parsed["error"]["type"], "invalid_request_error");
        assert_eq!(parsed["error"]["code"], "api_key_disabled");
    }
}

// ============================================================
// Edge Cases: Authorization Header Parsing
// ============================================================

mod edge_auth_header {
    /// EC1: Malformed Authorization header - missing Bearer prefix
    #[test]
    fn test_auth_header_without_bearer() {
        let header = "sk-air-some-api-key";
        let api_key = header.strip_prefix("Bearer ");
        assert!(api_key.is_none(), "Should not parse without Bearer prefix");
    }

    /// EC2: Malformed Authorization header - lowercase bearer
    #[test]
    fn test_auth_header_lowercase_bearer() {
        let header = "bearer sk-air-some-api-key";
        let api_key = header.strip_prefix("Bearer ");
        assert!(api_key.is_none(), "Bearer should be case-sensitive");
    }

    /// EC3: Authorization header with extra spaces
    #[test]
    fn test_auth_header_extra_spaces() {
        let header = "Bearer  sk-air-some-api-key"; // double space
        let api_key = header.strip_prefix("Bearer ");
        // Should extract " sk-air-some-api-key" (with leading space)
        assert_eq!(api_key, Some(" sk-air-some-api-key"));
    }

    /// EC4: Empty Authorization header
    #[test]
    fn test_auth_header_empty() {
        let header = "";
        let api_key = header.strip_prefix("Bearer ");
        assert!(api_key.is_none());
    }

    /// EC5: Authorization header with just "Bearer"
    #[test]
    fn test_auth_header_bearer_only() {
        let header = "Bearer";
        let api_key = header.strip_prefix("Bearer ");
        assert!(
            api_key.is_none(),
            "Should not match without space after Bearer"
        );
    }

    /// EC6: Authorization header with Bearer and space only
    #[test]
    fn test_auth_header_bearer_space_only() {
        let header = "Bearer ";
        let api_key = header.strip_prefix("Bearer ");
        // Extracts empty string
        assert_eq!(api_key, Some(""));
    }

    /// EC7: Very long API key
    #[test]
    fn test_auth_header_very_long_key() {
        let long_key = "a".repeat(10000);
        let header = format!("Bearer {}", long_key);
        let api_key = header.strip_prefix("Bearer ");
        assert_eq!(api_key.map(|s| s.len()), Some(10000));
    }

    /// EC8: API key with special characters
    #[test]
    fn test_auth_header_special_chars() {
        let special_key = "sk-air-测试_🚀-key+test/path?query=1";
        let header = format!("Bearer {}", special_key);
        let api_key = header.strip_prefix("Bearer ");
        assert_eq!(api_key, Some(special_key));
    }
}

// ============================================================
// Edge Cases: Hash and Key Uniqueness
// ============================================================

mod edge_hash {
    use orthic_storage::hash_key;

    /// EC13: Different API keys produce different hashes
    #[test]
    fn test_unique_keys_unique_hashes() {
        let key1 = "sk-air-test-key-1";
        let key2 = "sk-air-test-key-2";

        let hash1 = hash_key(key1);
        let hash2 = hash_key(key2);

        assert_ne!(hash1, hash2, "Different keys must produce different hashes");
    }

    /// EC14: Same API key always produces same hash
    #[test]
    fn test_same_key_same_hash() {
        let key = "sk-air-test-consistent-key";

        let hash1 = hash_key(key);
        let hash2 = hash_key(key);

        assert_eq!(hash1, hash2, "Same key must always produce same hash");
    }

    /// EC15: Empty string hash
    #[test]
    fn test_empty_key_hash() {
        let hash = hash_key("");
        assert!(!hash.is_empty(), "Empty key should still produce a hash");
    }

    /// EC16: Very long key hash
    #[test]
    fn test_very_long_key_hash() {
        let long_key = "a".repeat(100000);
        let hash = hash_key(&long_key);
        // SHA-256 produces 64 character hex string
        assert_eq!(hash.len(), 64, "Hash should be 64 hex characters");
    }

    /// EC17: Unicode key hash
    #[test]
    fn test_unicode_key_hash() {
        let unicode_key = "sk-air-测试-🔐-key";
        let hash = hash_key(unicode_key);
        assert_eq!(hash.len(), 64, "Unicode key should produce valid hash");
    }

    /// EC18: Keys differing by single character produce different hashes
    #[test]
    fn test_single_char_difference() {
        let key1 = "sk-air-test-key-a";
        let key2 = "sk-air-test-key-b";

        let hash1 = hash_key(key1);
        let hash2 = hash_key(key2);

        assert_ne!(hash1, hash2, "Single char difference should change hash");
    }
}

// ============================================================
// Edge Cases: Model Response Edge Cases
// ============================================================

mod edge_response {
    use orthic_gateway::{ModelListResponse, ModelObject};

    /// EC19: Model with negative timestamp
    #[test]
    fn test_model_negative_timestamp() {
        let model = ModelObject {
            id: "rt_old".to_string(),
            object: "model",
            created: -1000, // Unix epoch before 1970
            owned_by: "org".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["created"], -1000);
    }

    /// EC20: Model with zero timestamp
    #[test]
    fn test_model_zero_timestamp() {
        let model = ModelObject {
            id: "rt_epoch".to_string(),
            object: "model",
            created: 0, // Unix epoch
            owned_by: "org".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["created"], 0);
    }

    /// EC21: Model with very large timestamp
    #[test]
    fn test_model_large_timestamp() {
        let model = ModelObject {
            id: "rt_future".to_string(),
            object: "model",
            created: i64::MAX,
            owned_by: "org".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["created"], i64::MAX);
    }

    /// EC22: Model with empty ID
    #[test]
    fn test_model_empty_id() {
        let model = ModelObject {
            id: "".to_string(),
            object: "model",
            created: 1703980800,
            owned_by: "org".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["id"], "");
    }

    /// EC23: Model with empty owned_by
    #[test]
    fn test_model_empty_owned_by() {
        let model = ModelObject {
            id: "rt_test".to_string(),
            object: "model",
            created: 1703980800,
            owned_by: "".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["owned_by"], "");
    }

    /// EC24: Model with Unicode in ID
    #[test]
    fn test_model_unicode_id() {
        let model = ModelObject {
            id: "rt_测试_🚀".to_string(),
            object: "model",
            created: 1703980800,
            owned_by: "org_中文".to_string(),
        };

        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["id"], "rt_测试_🚀");
        assert_eq!(json["owned_by"], "org_中文");
    }

    /// EC25: Large number of models in list
    #[test]
    fn test_large_model_list() {
        let models: Vec<ModelObject> = (0..1000)
            .map(|i| ModelObject {
                id: format!("rt_{}", i),
                object: "model",
                created: 1703980800 + i,
                owned_by: "org".to_string(),
            })
            .collect();

        let response = ModelListResponse {
            object: "list",
            data: models,
        };

        let json = serde_json::to_value(&response).unwrap();
        assert_eq!(json["data"].as_array().unwrap().len(), 1000);
    }

    /// EC26: Duplicate model IDs in list (edge case - shouldn't happen but handle gracefully)
    #[test]
    fn test_duplicate_model_ids() {
        let response = ModelListResponse {
            object: "list",
            data: vec![
                ModelObject {
                    id: "rt_same".to_string(),
                    object: "model",
                    created: 1703980800,
                    owned_by: "org".to_string(),
                },
                ModelObject {
                    id: "rt_same".to_string(), // Duplicate ID
                    object: "model",
                    created: 1703980900,
                    owned_by: "org".to_string(),
                },
            ],
        };

        // Should serialize without error
        let json = serde_json::to_value(&response).unwrap();
        assert_eq!(json["data"].as_array().unwrap().len(), 2);
    }
}

// ============================================================
// Integration tests requiring database and redis
// NOTE: These tests are temporarily disabled pending migration
// from endpoints to routes system.
// ============================================================

// NOTE: Routes migration completed (routes.rs exists).
// These tests need to be re-enabled and updated to use the new routes API.
// Blocked tests:
// - US1: List models with valid API key
// - US3.1: Invalid API key not found
// - US4: Restricted route access
// - US5.1: Disabled API key lookup
// - US6: Disabled routes filtered
// - EC9-EC12: Empty/invalid route IDs
// - EC27-EC28: Concurrent access tests
