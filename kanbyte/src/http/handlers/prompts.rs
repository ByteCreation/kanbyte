//! Stage-prompt handlers (add-stage-prompt-files): the project-committed
//! prompt files behind the parity endpoints — resolved `content` + `source`
//! (`project`/`default`) on reads, file writes on the two write doors. The
//! project's git history IS the version log (the DB version log is retired —
//! no `versions` endpoint). No human-only path: the Settings section travels
//! these same endpoints.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::agent_registry;
use crate::application::settings::SettingsService;
use crate::application::stage_prompts::{self, ResolvedStagePrompt};
use crate::domain::{SettingKey, Stage};
use crate::http::handlers::serializers::stage_str;

/// Parses a stage from its API string form (the lowercase stage names the
/// serializers and file names use). `None` for unknown values — the handlers
/// turn that into a 422 (the unknown-todo-status pattern).
fn parse_stage(value: &str) -> Option<Stage> {
    match value {
        "brief" => Some(Stage::Brief),
        "spec" => Some(Stage::Spec),
        "tasks" => Some(Stage::Tasks),
        "review" => Some(Stage::Review),
        "test" => Some(Stage::Test),
        "done" => Some(Stage::Done),
        _ => None,
    }
}

/// The six stages in flow order — the iteration order of the index endpoint
/// (and the settings page's `stage_prompts` prop, add-stage-prompt-files 4.2).
pub(crate) const FLOW_ORDER: [Stage; 6] = [
    Stage::Brief,
    Stage::Spec,
    Stage::Tasks,
    Stage::Review,
    Stage::Test,
    Stage::Done,
];

/// One stage's resolved prompt: content (the BODY — frontmatter stripped) +
/// source badge + the selected model (`null` when unset — the F1-A frontmatter
/// `model:` key; the DB `version` field is dropped — git owns the history).
/// Shared with the settings page's `stage_prompts` prop — the page renders the
/// identical wire shape.
pub(crate) fn prompt_json(stage: Stage, prompt: &ResolvedStagePrompt) -> Value {
    json!({
        "stage": stage_str(stage),
        "content": prompt.content,
        "source": prompt.source.as_str(),
        "model": prompt.model,
    })
}

/// The project directory the write doors target — the shared guard
/// (enforce-config-dependencies decision 2: the hardcoded RAW 422 is
/// REPLACED by the unified actionable refusal, not duplicated — the message
/// names `project_dir` (the existing e2e toast pin survives) and the
/// structured body carries the link's key/label/section).
async fn writable_project_dir() -> laravel::Result<String> {
    let settings = SettingsService::new();
    settings
        .ensure_config_prerequisites(&[SettingKey::ProjectDir], |prerequisite| {
            format!(
                "you must set {} before stage prompts can be saved",
                prerequisite.as_str()
            )
        })
        .await?;
    // The guard resolved the key through the same process-wide conf cache —
    // the read cannot miss; the fallback keeps the type total.
    settings.project_dir().await?.ok_or_else(|| {
        laravel::abort_with(
            500,
            "project_dir unset after the guard passed — conf cache inconsistency",
        )
    })
}

/// `PUT /api/prompts/{stage}` input: the file's new content + the optional
/// stage model. Content presence and non-blankness ride the framework's
/// required-field contract (a blank prompt is meaningless — resolution falls
/// through to stock; un-setting is deleting the file, a git operation, not an
/// API write). The model is the F1-A frontmatter `model:` key: `null`/absent
/// unsets (clears the frontmatter), a value is the `providerID/modelID` pin
/// (the registry's ONE pin rule — 422 on a malformed shape).
#[laravel::input]
#[validate(anyone)]
pub struct UpdatePrompt {
    pub content: String,
    pub model: Option<String>,
}

/// `GET /api/prompts` — every stage's resolved prompt in flow order (all six
/// always resolve: the stock fallback can never be missing).
pub async fn index() -> laravel::Result<Json<Value>> {
    let mut prompts = Vec::new();
    for stage in FLOW_ORDER {
        prompts.push(prompt_json(stage, &stage_prompts::resolve(stage).await?));
    }
    Ok(Json(json!({ "prompts": prompts })))
}

/// `GET /api/prompts/{stage}` — the stage's resolved prompt (the project file
/// when present and non-blank, else the embedded stock). 422 on an unknown
/// stage.
pub async fn show(Params(stage): Params<String>) -> laravel::Result<Json<Value>> {
    let stage = parse_stage(&stage).ok_or_else(|| laravel::abort_with(422, format!("unknown stage {stage}")))?;
    Ok(Json(
        json!({ "prompt": prompt_json(stage, &stage_prompts::resolve(stage).await?) }),
    ))
}

/// `PUT /api/prompts/{stage}` — write the stage's project prompt file
/// (creating the directory + file as needed; the model rides the file's F1-A
/// frontmatter); the next trigger resolves the new content with no restart.
/// 422 on an unknown stage, an unset `project_dir`, or a malformed model.
pub async fn update(Params(stage): Params<String>, Valid(input): Valid<UpdatePrompt>) -> laravel::Result<Json<Value>> {
    let stage = parse_stage(&stage).ok_or_else(|| laravel::abort_with(422, format!("unknown stage {stage}")))?;
    if let Some(model) = input.model.as_deref() {
        agent_registry::validate_model(model)?;
    }
    let project_dir = writable_project_dir().await?;
    stage_prompts::write_project_prompt(&project_dir, stage, &input.content, input.model.as_deref())?;
    Ok(Json(
        json!({ "prompt": prompt_json(stage, &stage_prompts::resolve(stage).await?) }),
    ))
}

/// `POST /api/prompts/{stage}/restore-default` — copy the embedded stock
/// content INTO the project file (the file remains: visible and diffable in
/// git, source badge `project`). The restore is CONTENT-ONLY (F3-i): the
/// stage's model selection (the file's frontmatter `model:` key) is PRESERVED
/// — restoring the prompt does not clear the user's model choice. 422 on an
/// unknown stage or an unset `project_dir`.
pub async fn restore_default(Params(stage): Params<String>) -> laravel::Result<Json<Value>> {
    let stage = parse_stage(&stage).ok_or_else(|| laravel::abort_with(422, format!("unknown stage {stage}")))?;
    let project_dir = writable_project_dir().await?;
    let existing_model = stage_prompts::resolve(stage).await?.model;
    stage_prompts::write_project_prompt(
        &project_dir,
        stage,
        stage_prompts::stock_prompt(stage),
        existing_model.as_deref(),
    )?;
    Ok(Json(
        json!({ "prompt": prompt_json(stage, &stage_prompts::resolve(stage).await?) }),
    ))
}
