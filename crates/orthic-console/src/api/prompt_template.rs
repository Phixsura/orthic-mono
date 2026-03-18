//! Prompt template management API.
//!
//! CRUD endpoints for prompt templates with versioning and test rendering.
//!
//! - `GET /prompt-templates` — list with search/tag filter
//! - `POST /prompt-templates` — create
//! - `GET /prompt-templates/tags` — distinct tags
//! - `GET /prompt-templates/:id` — get
//! - `PATCH /prompt-templates/:id` — update
//! - `DELETE /prompt-templates/:id` — delete
//! - `GET /prompt-templates/:id/versions` — version history
//! - `POST /prompt-templates/:id/publish` — mark as published
//! - `POST /prompt-templates/:id/test` — render with test variables

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Extension, Json, Router,
};
use orthic_storage::{gen_id, IdPrefix, PromptTemplateChangeset};
use orthic_telemetry::info_;
use std::sync::Arc;

use crate::dto::{
    normalize_pagination, CreatePromptTemplateRequest, ListPromptTemplatesParams,
    PromptTemplateListResponse, PromptTemplateResponse, PromptTemplateSummaryResponse,
    PromptTemplateTagsResponse, PromptTemplateVersionListResponse, TestPromptTemplateRequest,
    TestPromptTemplateResponse, UpdatePromptTemplateRequest,
};
use crate::error::ConsoleError;
use crate::middleware::{StrictWorkspaceId, UserContext};
use crate::state::AppState;

type ConsoleResult<T> = Result<T, ConsoleError>;

/// Valid template modes.
const VALID_MODES: &[&str] = &["prepend", "append", "replace", "system"];

pub fn prompt_template_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(list_templates).post(create_template))
        .route("/tags", get(list_tags))
        .route(
            "/{id}",
            get(get_template).patch(update_template).delete(delete_template),
        )
        .route("/{id}/versions", get(list_versions))
        .route("/{id}/publish", post(publish_template))
        .route("/{id}/test", post(test_template))
}

// ============================================================
// Handlers
// ============================================================

async fn list_templates(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListPromptTemplatesParams>,
) -> ConsoleResult<Json<PromptTemplateListResponse>> {
    let (page, per_page) = normalize_pagination(params.page, params.per_page);
    let (items, total) = state
        .store
        .list_prompt_templates(
            &workspace_id,
            params.search.as_deref(),
            params.tag.as_deref(),
            page,
            per_page,
        )
        .await
        .map_err(ConsoleError::from)?;

    let total_pages = (total + per_page - 1) / per_page;
    Ok(Json(PromptTemplateListResponse {
        data: items
            .into_iter()
            .map(PromptTemplateSummaryResponse::from)
            .collect(),
        total,
        page,
        per_page,
        total_pages,
    }))
}

async fn create_template(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<CreatePromptTemplateRequest>,
) -> ConsoleResult<(StatusCode, Json<PromptTemplateResponse>)> {
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(ConsoleError::validation_error("template name is required"));
    }
    if req.template.trim().is_empty() {
        return Err(ConsoleError::validation_error(
            "template content is required",
        ));
    }
    if !VALID_MODES.contains(&req.mode.as_str()) {
        return Err(ConsoleError::validation_error(
            "mode must be one of: prepend, append, replace, system",
        ));
    }

    let org_id = user.org_id.unwrap_or_else(|| workspace_id.clone());

    // Auto-increment version based on existing templates with same name
    let max_version = state
        .store
        .get_prompt_template_max_version(&workspace_id, &name)
        .await
        .map_err(ConsoleError::from)?;

    let id = gen_id(IdPrefix::PromptTemplate);
    let cs = PromptTemplateChangeset::new()
        .workspace_id(&workspace_id)
        .organization_id(&org_id)
        .name(&name)
        .description(req.description)
        .template(req.template)
        .mode(req.mode)
        .variables_schema(req.variables_schema)
        .tags(req.tags)
        .version(max_version + 1)
        .creator_id(&user.user_id);

    let template = state
        .store
        .create_prompt_template(&id, cs)
        .await
        .map_err(ConsoleError::from)?;

    info_!(workspace_id = %workspace_id, template_id = %id, name = %name, "prompt template created");
    Ok((
        StatusCode::CREATED,
        Json(PromptTemplateResponse::from(template)),
    ))
}

async fn get_template(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<PromptTemplateResponse>> {
    let template = state
        .store
        .get_prompt_template(&id, &workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    Ok(Json(PromptTemplateResponse::from(template)))
}

async fn update_template(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdatePromptTemplateRequest>,
) -> ConsoleResult<Json<PromptTemplateResponse>> {
    let mut cs = PromptTemplateChangeset::new();

    if let Some(name) = req.name {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ConsoleError::validation_error(
                "template name cannot be empty",
            ));
        }
        cs.name = Some(trimmed);
    }
    if let Some(desc) = req.description {
        cs.description = Some(Some(desc));
    }
    if let Some(tmpl) = req.template {
        if tmpl.trim().is_empty() {
            return Err(ConsoleError::validation_error(
                "template content cannot be empty",
            ));
        }
        cs.template = Some(tmpl);
    }
    if let Some(mode) = req.mode {
        if !VALID_MODES.contains(&mode.as_str()) {
            return Err(ConsoleError::validation_error(
                "mode must be one of: prepend, append, replace, system",
            ));
        }
        cs.mode = Some(mode);
    }
    if let Some(schema) = req.variables_schema {
        cs.variables_schema = Some(Some(schema));
    }
    if let Some(tags) = req.tags {
        cs.tags = Some(tags);
    }
    if let Some(published) = req.is_published {
        cs.is_published = Some(published);
    }

    let template = state
        .store
        .update_prompt_template(&id, &workspace_id, cs)
        .await
        .map_err(ConsoleError::from)?;

    Ok(Json(PromptTemplateResponse::from(template)))
}

async fn delete_template(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<StatusCode> {
    let deleted = state
        .store
        .delete_prompt_template(&id, &workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    if deleted {
        info_!(workspace_id = %workspace_id, template_id = %id, "prompt template deleted");
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ConsoleError::not_found("prompt_template"))
    }
}

async fn list_versions(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<PromptTemplateVersionListResponse>> {
    // First get the template to find its name
    let template = state
        .store
        .get_prompt_template(&id, &workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    let versions = state
        .store
        .list_prompt_template_versions(&workspace_id, &template.name)
        .await
        .map_err(ConsoleError::from)?;

    Ok(Json(PromptTemplateVersionListResponse {
        versions: versions
            .into_iter()
            .map(PromptTemplateSummaryResponse::from)
            .collect(),
    }))
}

async fn publish_template(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<PromptTemplateResponse>> {
    let cs = PromptTemplateChangeset::new().is_published(true);
    let template = state
        .store
        .update_prompt_template(&id, &workspace_id, cs)
        .await
        .map_err(ConsoleError::from)?;

    info_!(workspace_id = %workspace_id, template_id = %id, "prompt template published");
    Ok(Json(PromptTemplateResponse::from(template)))
}

async fn test_template(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<TestPromptTemplateRequest>,
) -> ConsoleResult<Json<TestPromptTemplateResponse>> {
    let template = state
        .store
        .get_prompt_template(&id, &workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    // Simple variable substitution: replace {{var_name}} with values from JSON
    let mut rendered = template.template.clone();
    if let Some(obj) = req.variables.as_object() {
        for (key, value) in obj {
            let placeholder = format!("{{{{{}}}}}", key);
            let replacement = match value {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            rendered = rendered.replace(&placeholder, &replacement);
        }
    }

    Ok(Json(TestPromptTemplateResponse { rendered }))
}

async fn list_tags(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<Json<PromptTemplateTagsResponse>> {
    let tags = state
        .store
        .list_prompt_template_tags(&workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    Ok(Json(PromptTemplateTagsResponse { tags }))
}
