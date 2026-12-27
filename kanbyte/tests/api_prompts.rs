//! add-stage-prompt-files gate — the file-resolved prompt surface: the index/
//! show endpoints carry the resolved `content` + `source` (`project`/
//! `default`); the write doors (`PUT /api/prompts/{stage}`, `POST
//! /api/prompts/{stage}/restore-default`) write the PROJECT's committed
//! files; the versions route is gone (the project's git history is the
//! version log). Scope: `prompts:read` / `prompts:write` (the write scope is
//! additive — semantic precision over a smaller vocabulary, the E-1b
//! principle).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::settings::SettingsService;
use app::application::stage_prompts::{PromptSource, project_prompt_path, stock_prompt};
use app::domain::{Actor, SettingKey, Stage};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;

/// Fake, non-secret placeholder token values (reviewer N2).
const TICKETS_TOKEN: &str = "fake-test-token-prompt-tickets-only-00000000000000";
const PROMPTS_TOKEN: &str = "fake-test-token-prompt-reader-0000000000000000000000000";
const PROMPTS_WRITE_TOKEN: &str = "fake-test-token-prompt-writer-0000000000000000000000";
const AGENT_TOKEN: &str = "fake-test-token-prompt-contract-agent-000000000000000";

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// A unique scratch project directory (the prompts live under
/// `<dir>/kanbyte/prompts/`), created empty.
fn scratch_project_dir() -> PathBuf {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("kanbyte-test-prompts-{}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Point the app's `project_dir` setting at a fresh scratch project directory
/// (the file tier — the same door the settings page uses).
async fn set_project_dir(dir: &Path) {
    SettingsService::new()
        .set(SettingKey::ProjectDir, dir.to_string_lossy().as_ref(), Actor::Auto)
        .await
        .unwrap();
}

#[laravel::test]
async fn the_index_lists_every_stage_resolved_with_its_source(app: Application) {
    // project_dir unset ⇒ every stage resolves the embedded stock.
    let body = app.get("/api/prompts").await.assert_ok().json();
    let prompts = body["prompts"].as_array().expect("the prompts array");
    assert_eq!(prompts.len(), 6, "all six stages always resolve");

    let stages: Vec<&str> = prompts.iter().map(|prompt| prompt["stage"].as_str().unwrap()).collect();
    assert_eq!(
        stages,
        ["brief", "spec", "tasks", "review", "test", "done"],
        "flow order"
    );
    for prompt in prompts {
        assert_eq!(
            prompt["source"],
            PromptSource::Default.as_str(),
            "unset project_dir ⇒ stock"
        );
        assert!(!prompt["content"].as_str().unwrap().trim().is_empty());
    }

    // The stock content IS the embedded file (spot-check one stage).
    let spec = prompts.iter().find(|prompt| prompt["stage"] == "spec").unwrap();
    assert_eq!(spec["content"], stock_prompt(Stage::Spec));
}

#[laravel::test]
async fn a_project_file_customizes_its_stage_and_the_source_reads_project(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    std::fs::create_dir_all(
        project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec)
            .parent()
            .unwrap(),
    )
    .unwrap();
    std::fs::write(
        project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec),
        "the project's custom spec prompt",
    )
    .unwrap();

    let body = app.get("/api/prompts/spec").await.assert_ok().json();
    assert_eq!(body["prompt"]["content"], "the project's custom spec prompt");
    assert_eq!(body["prompt"]["source"], PromptSource::Project.as_str());

    // The index reflects the mix: spec customized, the rest stock.
    let body = app.get("/api/prompts").await.assert_ok().json();
    let prompts = body["prompts"].as_array().unwrap();
    let sources: Vec<(&str, &str)> = prompts
        .iter()
        .map(|prompt| (prompt["stage"].as_str().unwrap(), prompt["source"].as_str().unwrap()))
        .collect();
    assert_eq!(
        sources,
        [
            ("brief", "default"),
            ("spec", "project"),
            ("tasks", "default"),
            ("review", "default"),
            ("test", "default"),
            ("done", "default"),
        ]
    );

    // A BLANK file is unset — the stage falls back to stock.
    std::fs::write(
        project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Review),
        "   \n\n",
    )
    .unwrap();
    let body = app.get("/api/prompts/review").await.assert_ok().json();
    assert_eq!(body["prompt"]["source"], PromptSource::Default.as_str());
    assert_eq!(body["prompt"]["content"], stock_prompt(Stage::Review));
}

/// Task 1.3 boundary pin (refine-settings-ux-and-prompt-variables item 1):
/// the READ paths serve the RAW template. `{ticket_ref}` substitutes at
/// DELIVERY only (`deliver_stage_prompt`); the settings editors + `GET
/// /api/prompts` / `GET /api/prompts/{stage}` keep the literal token, so a
/// future substitution leak into a read fails HERE (the delivery-side
/// mechanism must never change the wire shape — no E-gate impact).
#[laravel::test]
async fn the_read_paths_serve_the_raw_template_with_literal_variables(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    std::fs::create_dir_all(
        project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec)
            .parent()
            .unwrap(),
    )
    .unwrap();
    let raw = "work on {ticket_ref}; track /api/todos/{todo_id}; name {ROLE}";
    std::fs::write(project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec), raw).unwrap();

    // The show endpoint: the project file's RAW template — tokens literal.
    let body = app.get("/api/prompts/spec").await.assert_ok().json();
    assert_eq!(
        body["prompt"]["content"], raw,
        "the show endpoint serves the raw template"
    );

    // The index: the stock stages keep their literal tokens too (the stock
    // brief carries {ticket_ref} — it rides the wire unsubstituted).
    let body = app.get("/api/prompts").await.assert_ok().json();
    let prompts = body["prompts"].as_array().unwrap();
    let brief = prompts.iter().find(|prompt| prompt["stage"] == "brief").unwrap();
    assert!(
        brief["content"].as_str().unwrap().contains("{ticket_ref}"),
        "the index serves the stock template literally"
    );
    let spec = prompts.iter().find(|prompt| prompt["stage"] == "spec").unwrap();
    assert_eq!(spec["content"], raw, "the index serves the project file raw");
}

#[laravel::test]
async fn a_put_writes_the_project_file_and_the_next_read_reflects_it(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    // The directory does not exist yet — the write creates it + the file.
    app.put("/api/prompts/spec")
        .json(json!({ "content": "the written spec prompt" }))
        .await
        .assert_ok()
        .assert_json(json!({
            "prompt": { "stage": "spec", "content": "the written spec prompt", "source": "project" }
        }));

    let path = project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "the written spec prompt");

    // The uncached read reflects the write on the next call.
    let body = app.get("/api/prompts/spec").await.assert_ok().json();
    assert_eq!(body["prompt"]["content"], "the written spec prompt");
    assert_eq!(body["prompt"]["source"], PromptSource::Project.as_str());

    // An unknown stage is invalid input (422, the unknown-stage pattern).
    app.put("/api/prompts/bogus")
        .json(json!({ "content": "x" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn the_write_doors_refuse_without_a_project_dir(app: Application) {
    // project_dir unset: the prompts live in the project's files — with no
    // docroot there is nowhere to write (422, no state change).
    app.put("/api/prompts/spec")
        .json(json!({ "content": "x" }))
        .await
        .assert_status(422);
    app.post("/api/prompts/spec/restore-default").await.assert_status(422);
}

#[laravel::test]
async fn restore_default_writes_the_stock_content_into_the_project_file(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    // Customize, then restore: the stock content lands IN the project file
    // (the file remains — visible and diffable in git; the source badge reads
    // `project` even though the content equals stock).
    app.put("/api/prompts/spec")
        .json(json!({ "content": "a customization to revert" }))
        .await
        .assert_ok();
    app.post("/api/prompts/spec/restore-default")
        .await
        .assert_ok()
        .assert_json(json!({
            "prompt": { "stage": "spec", "content": stock_prompt(Stage::Spec), "source": "project" }
        }));

    let path = project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), stock_prompt(Stage::Spec));
}

#[laravel::test]
async fn the_versions_endpoint_is_gone_and_unknown_stages_refuse(app: Application) {
    // The DB version log is retired — the project's git history IS the
    // version log; the route no longer exists (404).
    app.get("/api/prompts/spec/versions").await.assert_status(404);

    // An unknown stage is invalid input (422) on every door.
    app.get("/api/prompts/bogus").await.assert_status(422);
}

#[laravel::test]
async fn the_prompt_surface_follows_the_auth_contract(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    AgentTokenRepository
        .create("tickets-only", TICKETS_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();
    AgentTokenRepository
        .create("prompt-reader", PROMPTS_TOKEN, vec!["prompts:read".to_string()])
        .await
        .unwrap();
    AgentTokenRepository
        .create(
            "prompt-writer",
            PROMPTS_WRITE_TOKEN,
            vec!["prompts:read".to_string(), "prompts:write".to_string()],
        )
        .await
        .unwrap();

    // Invalid token ⇒ 401.
    app.get("/api/prompts")
        .token("fake-test-token-never-issued-0000000000000000000000000000")
        .await
        .assert_status(401);
    // tickets:read does NOT grant prompts:read (the scopes are additive and
    // distinct — a token carries only what it declares).
    app.get("/api/prompts").token(TICKETS_TOKEN).await.assert_status(403);
    // The read scope reads — and does NOT write.
    app.get("/api/prompts").token(PROMPTS_TOKEN).await.assert_ok();
    app.get("/api/prompts/spec").token(PROMPTS_TOKEN).await.assert_ok();
    app.put("/api/prompts/spec")
        .token(PROMPTS_TOKEN)
        .json(json!({ "content": "x" }))
        .await
        .assert_status(403);
    app.post("/api/prompts/spec/restore-default")
        .token(PROMPTS_TOKEN)
        .await
        .assert_status(403);
    // The write scope reads AND writes.
    app.put("/api/prompts/spec")
        .token(PROMPTS_WRITE_TOKEN)
        .json(json!({ "content": "the agent's edit" }))
        .await
        .assert_ok();
    app.post("/api/prompts/spec/restore-default")
        .token(PROMPTS_WRITE_TOKEN)
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_new_scope_issues_through_the_token_surface(app: Application) {
    // The additive vocabulary (prompts:write) issues like any other scope —
    // issuance validates against the same entry list.
    app.post("/api/tokens")
        .json(json!({ "name": "agent", "scopes": ["prompts:read", "prompts:write", "runs:write"] }))
        .await
        .assert_created()
        .assert_json(json!({
            "token": { "scopes": ["prompts:read", "prompts:write", "runs:write"] }
        }));
}

/// The add-stage-prompt-files dual-path pilot (task 5.6) — a prompt edit via
/// the UI path (no bearer token ⇒ HumanUi) and via the API path (scoped token
/// ⇒ its channel) yield IDENTICAL resulting state: the same resolved prompt
/// (content + source) and the same file on disk. Prompt writes emit NO event
/// (the project's git history is the version log — the retired
/// `stage_prompt_version_appended` is gone), so the parity comparison is
/// state-only: both sides run the SAME self-contained write, and the sides
/// differ only in the (unrecorded) actor.
#[laravel::test]
async fn the_prompt_write_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    AgentTokenRepository
        .create(
            "contract-agent",
            AGENT_TOKEN,
            vec![
                "prompts:read".to_string(),
                "prompts:write".to_string(),
                "actor:overseer-agent".to_string(),
            ],
        )
        .await
        .unwrap();

    // Side A — the UI path (the Stage prompts section's Save): the same
    // self-contained write the pane's editor drives.
    app.put("/api/prompts/spec")
        .json(json!({ "content": "the pilot's spec prompt" }))
        .await
        .assert_ok();
    let after_ui = app.get("/api/prompts/spec").await.assert_ok().json();

    // Side B — the agent API path: the identical write on the shared store.
    app.put("/api/prompts/spec")
        .token(AGENT_TOKEN)
        .json(json!({ "content": "the pilot's spec prompt" }))
        .await
        .assert_ok();
    let after_agent = app.get("/api/prompts/spec").await.assert_ok().json();

    assert_eq!(after_agent, after_ui, "the two paths converged on different state");
    assert_eq!(after_agent["prompt"]["source"], PromptSource::Project.as_str());
    assert_eq!(
        std::fs::read_to_string(project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec)).unwrap(),
        "the pilot's spec prompt",
        "the file on disk carries the written content"
    );

    // No NEW event-log rows from the writes: prompt writes are file writes,
    // not audited state changes (the git history is the version log). The
    // baseline carries the project_dir setup's own `config_changed` audit.
    let events = app::application::event_log::EventLogService::new();
    let baseline = events.count().await.unwrap();
    app.put("/api/prompts/spec")
        .json(json!({ "content": "a third write, counted" }))
        .await
        .assert_ok();
    assert_eq!(
        events.count().await.unwrap(),
        baseline,
        "prompt writes emit no events — the file IS the audit trail"
    );
}
