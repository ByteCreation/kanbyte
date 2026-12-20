//! Phase E-1b gate — stage-prompt read endpoints (task 5.1;
//! agent-integration R5): the current prompt version per stage (what
//! subsequent runs draw from) and the version log (an edit appends; prior
//! versions stay readable). Scope: `prompts:read` (additive vocabulary —
//! documented decision; the prompts are a resource of their own, not ticket
//! state).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::stage_prompts::StagePromptStore;
use app::domain::{Actor, Stage};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;

/// Fake, non-secret placeholder token values (reviewer N2).
const TICKETS_TOKEN: &str = "fake-test-token-prompt-tickets-only-00000000000000";
const PROMPTS_TOKEN: &str = "fake-test-token-prompt-reader-0000000000000000000000000";

#[laravel::test]
async fn the_prompts_index_lists_the_current_version_of_every_seeded_stage(app: Application) {
    // The Flow.drawio seeds (task 4.6) — one version per stage.
    assert_eq!(StagePromptStore::new().seed_if_empty().await.unwrap(), 6);

    app.get("/api/prompts").await.assert_ok().assert_json(json!({
        "prompts": [
            { "stage": "brief", "version": 1 },
            { "stage": "spec", "version": 1 },
            { "stage": "tasks", "version": 1 },
            { "stage": "review", "version": 1 },
            { "stage": "test", "version": 1 },
            { "stage": "done", "version": 1 },
        ]
    }));
}

#[laravel::test]
async fn the_stage_prompt_endpoint_reads_the_current_and_the_version_log(app: Application) {
    let store = StagePromptStore::new();
    store.seed_if_empty().await.unwrap();
    // An edit appends a version; subsequent runs use the latest (R5).
    store
        .append_version(Stage::Spec, "the edited spec prompt", Actor::OverseerAgent)
        .await
        .unwrap();

    app.get("/api/prompts/spec")
        .await
        .assert_ok()
        .assert_json(json!({ "prompt": { "stage": "spec", "version": 2, "content": "the edited spec prompt" } }));

    // The version log: oldest first, prior versions never overwritten.
    app.get("/api/prompts/spec/versions")
        .await
        .assert_ok()
        .assert_json(json!({
            "versions": [
                { "stage": "spec", "version": 1 },
                { "stage": "spec", "version": 2, "content": "the edited spec prompt" },
            ]
        }));

    // The index reflects the new current version (flow order; spec is v2).
    app.get("/api/prompts")
        .await
        .assert_ok()
        .assert_json(json!({ "prompts": [
            { "stage": "brief", "version": 1 },
            { "stage": "spec", "version": 2 },
            { "stage": "tasks", "version": 1 },
            { "stage": "review", "version": 1 },
            { "stage": "test", "version": 1 },
            { "stage": "done", "version": 1 },
        ] }));
}

#[laravel::test]
async fn unknown_stages_refuse_and_unseeded_stages_report_404(app: Application) {
    // Nothing seeded: the index is empty, a stage has no current version...
    app.get("/api/prompts")
        .await
        .assert_ok()
        .assert_json(json!({ "prompts": [] }));
    app.get("/api/prompts/brief").await.assert_status(404);
    app.get("/api/prompts/brief/versions")
        .await
        .assert_ok()
        .assert_json(json!({ "versions": [] }));

    // ...and an unknown stage is invalid input (422, the unknown-status pattern).
    app.get("/api/prompts/bogus").await.assert_status(422);
    app.get("/api/prompts/bogus/versions").await.assert_status(422);
}

#[laravel::test]
async fn the_prompt_reads_follow_the_auth_contract(app: Application) {
    assert_eq!(StagePromptStore::new().seed_if_empty().await.unwrap(), 6);

    AgentTokenRepository
        .create("tickets-only", TICKETS_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();
    AgentTokenRepository
        .create("prompt-reader", PROMPTS_TOKEN, vec!["prompts:read".to_string()])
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
    // The declared scope reads.
    app.get("/api/prompts").token(PROMPTS_TOKEN).await.assert_ok();
    app.get("/api/prompts/spec").token(PROMPTS_TOKEN).await.assert_ok();
    app.get("/api/prompts/spec/versions")
        .token(PROMPTS_TOKEN)
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_new_scopes_issue_through_the_token_surface(app: Application) {
    // The additive vocabulary (prompts:read / runs:write) issues like any
    // other scope — issuance validates against the same entry list.
    app.post("/api/tokens")
        .json(json!({ "name": "agent", "scopes": ["prompts:read", "runs:write"] }))
        .await
        .assert_created()
        .assert_json(json!({
            "token": { "scopes": ["prompts:read", "runs:write"] }
        }));
}
