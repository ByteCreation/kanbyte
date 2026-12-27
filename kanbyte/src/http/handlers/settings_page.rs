//! Settings page handler (add-settings-page task 6.1; board-ui): renders the
//! Inertia `Settings` page — every registry item grouped, with its effective
//! value, source, validation rules, and take-effect semantics.
//!
//! Thin client (design decision 9): the props are assembled through the SAME
//! [`SettingsService`] the parity endpoints use — the identical resolved
//! shape `GET /api/settings` serves (the shared [`setting_json`] serializer)
//! — so the page and the API can never drift apart. Inline edits call the
//! parity endpoints directly (`PUT`/`DELETE /api/settings/{key}`); the page
//! carries no UI-only state. The dedicated Stage prompts section
//! (add-stage-prompt-files 4.2) rides the same pattern: the `stage_prompts`
//! prop resolves through the file resolver the prompts endpoints use (the
//! identical `prompt_json` shape), and the section's Save / Restore default
//! travel `PUT`/`POST /api/prompts/...` — no human-only path.
//!
//! Decision 13: handler → application services only; props are JSON (the UI
//! never imports backend types).

use laravel::inertia::{self, Page, props};
use serde_json::Value;

use crate::application::agent_registry::AgentRegistryService;
use crate::application::settings::SettingsService;
use crate::application::stage_prompts;
use crate::http::handlers::prompts::{FLOW_ORDER, prompt_json};
use crate::http::handlers::serializers::agent_json;
use crate::http::handlers::settings::setting_json;

/// `GET /settings` — the settings page. Props:
///
/// - `settings` — every registry item resolved (db → env → default, read
///   now), in the D2 wire shape: `{key, group, group_description, label,
///   description, type, validation, value, source, env_default, takes_effect,
///   secret}` — identical to `GET /api/settings`. Secret items carry no value
///   (D5).
/// - `agents` — the agent registry (add-agent-registry; single fetch): every
///   entry with its name/role/model/icon/enabled — the Agents group renders
///   them as rows with inline add/edit/disable (through the parity endpoints,
///   the same thin-client pattern), and the `agent.default_assigned` choice
///   lists the ENABLED names as its options.
/// - `stage_prompts` — the six stages in flow order, each resolved through
///   the prompts endpoints' file resolver (add-stage-prompt-files 4.2):
///   `{stage, content, source, model}` — the identical wire shape
///   `GET /api/prompts` serves (`model`: the F1-A frontmatter `model:` key,
///   null when unset).
pub async fn show() -> laravel::Result<Page> {
    let settings = SettingsService::new().all().await?;
    let agents: Vec<Value> = AgentRegistryService::new()
        .list()
        .await?
        .iter()
        .map(agent_json)
        .collect();
    let mut stage_prompts: Vec<Value> = Vec::new();
    for stage in FLOW_ORDER {
        stage_prompts.push(prompt_json(stage, &stage_prompts::resolve(stage).await?));
    }
    Ok(inertia::render(
        "Settings",
        props! {
            settings => settings.iter().map(setting_json).collect::<Vec<_>>(),
            agents => agents,
            stage_prompts => stage_prompts,
        },
    ))
}
