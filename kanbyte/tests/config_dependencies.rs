//! enforce-config-dependencies gate — the universal dependency mechanism
//! (design.md decision 1): the shared guard (unset → the structured refusal;
//! set → Ok), the prompts write doors' actionable refusal (the generalized
//! 422 — decision 2), the ticket-creation gate (the NEW owner rule —
//! decision 8), and set()'s enforcement (via the guard — design.md §open
//! items records the honest scope: no settings→settings production
//! dependency exists today, so no per-key save refusal is observable; the
//! registry accessor's unit test pins the declarative hook in
//! domain/settings.rs).
//!
//! The wire OBSERVABLE (the spec's pins): the 422 carries the top-level
//! actionable `message` (the shape extractErrorMessage + the shared toast
//! read — the prompts door's message names `project_dir`, the existing e2e
//! pin) PLUS the structured `prerequisite` {key, label, section} body (the
//! frontend link's destination). The ticket door's message is its own pinned
//! wording ("you must set the project directory before tickets can be
//! created" — the label form; design.md §Sign-posting).

use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::json;

use app::application::settings::{ConfigPrerequisiteError, SettingsService};
use app::domain::{Actor, SettingKey};

/// Point the app's `project_dir` setting at a value (the file tier — the same
/// door the settings page uses; the api_prompts precedent).
async fn set_project_dir(value: &str) {
    SettingsService::new()
        .set(SettingKey::ProjectDir, value, Actor::Auto)
        .await
        .expect("project_dir saves");
}

#[laravel::test]
async fn the_guard_refuses_with_the_structured_refusal_while_unset_and_ok_once_set(_app: Application) {
    let settings = SettingsService::new();

    // project_dir UNSET (a fresh store) → the unified actionable refusal:
    // the 422 + the structured prerequisite body.
    let error = settings
        .ensure_config_prerequisites(&[SettingKey::ProjectDir], |prerequisite| {
            format!(
                "you must set {} before stage prompts can be saved",
                prerequisite.as_str()
            )
        })
        .await
        .expect_err("the unset prerequisite refuses");
    assert_eq!(error.status().as_u16(), 422, "the refusal is a 422");
    let config_error = error
        .downcast_ref::<ConfigPrerequisiteError>()
        .expect("the structured refusal type");
    assert_eq!(config_error.prerequisite, SettingKey::ProjectDir);
    assert_eq!(
        config_error.message,
        "you must set project_dir before stage prompts can be saved"
    );

    // The key SET → the guard passes (the block lifts).
    set_project_dir("/tmp/kanbyte-config-dependencies-guard").await;
    settings
        .ensure_config_prerequisites(&[SettingKey::ProjectDir], |prerequisite| {
            format!("msg {}", prerequisite.as_str())
        })
        .await
        .expect("a set prerequisite passes the guard");
}

#[laravel::test]
async fn the_prompts_write_doors_refuse_actionably_while_project_dir_is_unset(app: Application) {
    // project_dir UNSET (a fresh store) — the generalized refusal replaces
    // the hardcoded RAW 422 (decision 2): ONE shape, both write doors.
    let response = app
        .put("/api/prompts/brief")
        .json(json!({ "content": "a project prompt" }))
        .await;
    response.assert_status(422);
    let body = response.json();
    // The top-level message names the prerequisite by its KEY (the e2e toast
    // pin — settings.spec.ts — requires 'project_dir' in the refusal).
    assert_eq!(
        body["message"],
        "you must set project_dir before stage prompts can be saved"
    );
    // The structured additive body — the link's key/label/section.
    assert_eq!(body["prerequisite"]["key"], "project_dir");
    assert_eq!(body["prerequisite"]["label"], "Project directory");
    assert_eq!(body["prerequisite"]["section"], "Project");

    // The restore-default door: the SAME unified refusal.
    let response = app.post("/api/prompts/brief/restore-default").await;
    response.assert_status(422);
    let body = response.json();
    assert_eq!(
        body["message"],
        "you must set project_dir before stage prompts can be saved"
    );
    assert_eq!(body["prerequisite"]["key"], "project_dir");

    // The prerequisite SET → the door proceeds (the block lifts — the file
    // write lands under the project dir).
    let dir = std::env::temp_dir().join(format!("kanbyte-test-config-deps-prompts-{}", std::process::id()));
    set_project_dir(dir.to_string_lossy().as_ref()).await;
    app.put("/api/prompts/brief")
        .json(json!({ "content": "a project prompt" }))
        .await
        .assert_ok();
    let _ = std::fs::remove_dir_all(&dir);
}

#[laravel::test]
async fn the_ticket_creation_gate_refuses_while_project_dir_is_unset(app: Application) {
    // The NEW owner rule (decision 8): no ticket without essential config.
    // project_dir UNSET → the creation refuses BEFORE create_brief.
    let response = app
        .post("/api/tickets")
        .json(json!({ "title": "gated", "description": "no essential config yet" }))
        .await;
    response.assert_status(422);
    let body = response.json();
    // The ticket door's own pinned wording (the label form — design.md
    // §Sign-posting), + the structured body (the link to the Project section —
    // Batch F's group).
    assert_eq!(
        body["message"],
        "you must set the project directory before tickets can be created"
    );
    assert_eq!(body["prerequisite"]["key"], "project_dir");
    assert_eq!(body["prerequisite"]["label"], "Project directory");
    assert_eq!(body["prerequisite"]["section"], "Project");

    // No ticket was created (the gate slots in BEFORE create_brief).
    let tickets = app.get("/api/tickets").await.assert_ok().json();
    assert!(
        tickets["tickets"].as_array().expect("the tickets array").is_empty(),
        "the refusal creates no ticket"
    );

    // Essential config SET → ticket creation proceeds (the block lifts; the
    // fail-soft live_spawn spawn stays UNCHANGED — live_spawn is off by
    // default in a fresh store, so nothing spawns).
    set_project_dir("/tmp/kanbyte-config-dependencies-tickets").await;
    app.post("/api/tickets")
        .json(json!({ "title": "unlocked", "description": "essential config set" }))
        .await
        .assert_created();
}

#[laravel::test]
async fn the_settings_save_path_runs_the_guard_for_every_key(_app: Application) {
    // set()'s enforcement is AUTOMATIC (decision 1): the guard runs with the
    // key's declared prerequisites before every write. No production key
    // declares one today (the registry unit test pins the honest today-state)
    // — so the observable legs are: the guard mechanism itself (the guard
    // test above) + the save path still serving prerequisite-less keys while
    // essential config is unset (project_dir saves — it IS the prerequisite;
    // a prerequisite-less key saves too — the guard passes an empty list).
    set_project_dir("/tmp/kanbyte-config-dependencies-set").await;
    SettingsService::new()
        .set(SettingKey::Theme, "dark", Actor::Auto)
        .await
        .expect("a prerequisite-less key saves (the guard passes the empty list)");

    // The membership check (agent.default_assigned) stays referential — NOT a
    // prerequisite dependency (decision 3): the save refuses on an unknown
    // name with the pool's 422 (the existing behaviour, unchanged).
    let error = SettingsService::new()
        .set(SettingKey::AgentDefaultAssigned, "no-such-agent", Actor::Auto)
        .await
        .expect_err("the unknown agent name refuses");
    assert_eq!(error.status().as_u16(), 422);
}
