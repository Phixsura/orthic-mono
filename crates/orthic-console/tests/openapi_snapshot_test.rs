//! OpenAPI schema snapshot tests.
//!
//! Any change to the API schema (fields, types, endpoints) will fail these tests.
//! This forces developers to explicitly review and approve all API changes.
//!
//! After making intentional DTO changes, run:
//!   cargo insta review -p orthic-console
//!
//! To accept all changes at once:
//!   cargo insta test --features openapi -p orthic-console --accept

#[cfg(feature = "openapi")]
mod tests {
    use orthic_console::api::openapi::ApiDoc;
    use utoipa::OpenApi;

    /// Snapshot of all response/request schemas.
    /// Catches: field additions, removals, type changes, required changes.
    #[test]
    fn openapi_schemas_snapshot() {
        let spec = ApiDoc::openapi();
        let json: serde_json::Value =
            serde_json::from_str(&spec.to_pretty_json().unwrap()).unwrap();

        let schemas = &json["components"]["schemas"];
        insta::assert_json_snapshot!("openapi_schemas", schemas);
    }

    /// Snapshot of all API endpoint signatures.
    /// Catches: endpoint removals, method changes, parameter changes, response type changes.
    #[test]
    fn openapi_paths_snapshot() {
        let spec = ApiDoc::openapi();
        let json: serde_json::Value =
            serde_json::from_str(&spec.to_pretty_json().unwrap()).unwrap();

        let paths = &json["paths"];
        insta::assert_json_snapshot!("openapi_paths", paths);
    }
}
