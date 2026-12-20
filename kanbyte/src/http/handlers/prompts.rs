//! Stage-prompt read handlers (Phase E-1b; task 5.1; agent-integration R5):
//! the current prompt version per stage and the version log. Edits append
//! versions (the store's `append_version`); these endpoints are read-only.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::stage_prompts::StagePromptStore;
use crate::domain::Stage;
use crate::http::handlers::serializers::{prompt_json, stage_str};

/// Parses a stage from its API string form (the lowercase stage names the
/// serializers and DB columns use). `None` for unknown values — the handlers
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

/// The six stages in flow order — the iteration order of the index endpoint.
const FLOW_ORDER: [Stage; 6] = [
    Stage::Brief,
    Stage::Spec,
    Stage::Tasks,
    Stage::Review,
    Stage::Test,
    Stage::Done,
];

/// `GET /api/prompts` — the current version of every stage that has one, in
/// flow order (the prompt set subsequent runs draw from). Stages without a
/// version yet are omitted (seeding is a separate step — task 4.6).
pub async fn index() -> laravel::Result<Json<Value>> {
    let store = StagePromptStore::new();
    let mut prompts = Vec::new();
    for stage in FLOW_ORDER {
        if let Some(prompt) = store.current(stage).await? {
            prompts.push(prompt_json(&prompt));
        }
    }
    Ok(Json(json!({ "prompts": prompts })))
}

/// `GET /api/prompts/{stage}` — the stage's current prompt version (the one
/// subsequent runs use). 422 on an unknown stage; 404 when the stage has no
/// version yet.
pub async fn show(Params(stage): Params<String>) -> laravel::Result<Json<Value>> {
    let stage = parse_stage(&stage).ok_or_else(|| laravel::abort_with(422, format!("unknown stage {stage}")))?;
    let prompt = StagePromptStore::new()
        .current(stage)
        .await?
        .ok_or_else(|| laravel::abort_with(404, format!("stage {} has no prompt version yet", stage_str(stage))))?;
    Ok(Json(json!({ "prompt": prompt_json(&prompt) })))
}

/// `GET /api/prompts/{stage}/versions` — the stage's version log: every
/// version in append order, oldest first (an edit appends; prior versions
/// stay readable — agent-integration R5). Empty list when the stage has no
/// version yet.
pub async fn versions(Params(stage): Params<String>) -> laravel::Result<Json<Value>> {
    let stage = parse_stage(&stage).ok_or_else(|| laravel::abort_with(422, format!("unknown stage {stage}")))?;
    let versions = StagePromptStore::new().versions(stage).await?;
    Ok(Json(json!({
        "versions": versions.iter().map(prompt_json).collect::<Vec<_>>(),
    })))
}
