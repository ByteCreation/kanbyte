//! add-settings-page task 4.2 — the settings parity endpoints (D2): the
//! feature tests for every branch — the resolved listing (secrets valueless,
//! D5), the override write/clear cycle with its `config_changed` audit (D9),
//! the 404/422 refusals, and the scoped-token auth contract (401/403).
//!
//! No-bearer requests resolve to the HumanUi channel with every scope (G5):
//! the settings page writes through the SAME endpoints agents do — there is
//! no human-only path (api-parity R4).

use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::application::event_log::EventLogService;
use app::infra::sqlite::agent_tokens::AgentTokenRepository;

/// Fake, non-secret placeholder tokens (reviewer N2 hygiene).
const SETTINGS_AGENT_TOKEN: &str = "fake-test-token-settings-agent-00000000000000000";
const READ_ONLY_TOKEN: &str = "fake-test-token-settings-read-only-000000000000";

/// The `config_changed` events, oldest first.
async fn config_changes() -> Vec<app::infra::sqlite::events::StoredEvent> {
    EventLogService::new()
        .all_events()
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "config_changed")
        .collect()
}

#[laravel::test]
async fn the_settings_endpoint_lists_every_registry_item_resolved(app: Application) {
    let body = app.get("/api/settings").await.assert_ok().json();

    let settings = body["settings"].as_array().expect("the settings array");
    assert_eq!(settings.len(), 11, "every registry item is listed");

    // A fresh store: no overrides — every item resolves from env/default.
    assert!(settings.iter().all(|item| item["source"] != "db"));
    // The wire shape (D2): the full metadata + resolved value per item.
    let theme = settings
        .iter()
        .find(|item| item["key"] == "theme")
        .expect("theme is listed");
    assert_eq!(theme["group"], "Appearance");
    assert_eq!(theme["label"], "Theme");
    assert_eq!(theme["type"], "choice");
    assert_eq!(theme["source"], "default");
    assert!(theme["value"].is_null(), "unset theme = follow the OS (D3)");
    assert_eq!(theme["takes_effect"], "live (immediate re-render)");
    assert_eq!(theme["secret"], json!(false));

    // The pane helper metadata (redesign-settings-page D2): every item
    // carries its group's description; the absence leg (a group without one
    // renders without the helper line) is the domain's `group_description`
    // unit test.
    assert!(
        settings
            .iter()
            .all(|item| item["group_description"].as_str().is_some_and(|text| !text.is_empty())),
        "every item carries its group's pane description"
    );

    // The per-item description (restructure-settings-rows D1): every item
    // carries its "what this does" line (the row renders it; the exact
    // strings are the domain's pinned registry copy).
    assert!(
        settings
            .iter()
            .all(|item| item["description"].as_str().is_some_and(|text| !text.is_empty())),
        "every item carries its description"
    );

    // The secret item (D5): listed, valueless, never served.
    let secret = settings
        .iter()
        .find(|item| item["key"] == "opencode_password")
        .expect("the secret is listed");
    assert_eq!(secret["secret"], json!(true));
    assert!(secret["value"].is_null(), "a secret never carries a value");
    assert!(secret["env_default"].is_null(), "a secret is never read at all");

    // The typed wire form (D2): booleans as booleans, seconds as numbers.
    let live_spawn = settings
        .iter()
        .find(|item| item["key"] == "live_spawn")
        .expect("live_spawn is listed");
    assert!(live_spawn["value"].is_boolean());
    let heartbeat = settings
        .iter()
        .find(|item| item["key"] == "heartbeat_timeout_seconds")
        .expect("heartbeat_timeout_seconds is listed");
    assert!(heartbeat["value"].is_number());

    // The Agents group item (add-agent-registry, gap G4): listed, choice-typed,
    // unset by default (the pin chain falls through), no env tier.
    let default_assigned = settings
        .iter()
        .find(|item| item["key"] == "agent.default_assigned")
        .expect("agent.default_assigned is listed");
    assert_eq!(default_assigned["group"], "Agents");
    assert_eq!(default_assigned["type"], "choice");
    assert_eq!(default_assigned["source"], "default");
    assert!(
        default_assigned["value"].is_null(),
        "unset ⇒ the pin chain falls through"
    );
}

#[laravel::test]
async fn a_put_stores_the_override_and_audits_it(app: Application) {
    // HumanUi channel (no bearer — G5): the page's own door.
    let body = app
        .put("/api/settings/theme")
        .json(json!({ "value": "dark" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(body["setting"]["key"], "theme");
    assert_eq!(body["setting"]["value"], "dark");
    assert_eq!(body["setting"]["source"], "db");

    // A subsequent GET reflects the new effective value (D2 scenario).
    let listed = app.get("/api/settings").await.assert_ok().json();
    let theme = listed["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["key"] == "theme")
        .expect("theme is listed");
    assert_eq!(theme["value"], "dark");
    assert_eq!(theme["source"], "db");

    // The audit (D9): one ticketless config_changed with the old/new states.
    let changes = config_changes().await;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].actor, "human-UI");
    assert!(changes[0].ticket_reference.is_empty(), "settings events are ticketless");
    let detail: Value = serde_json::from_str(&changes[0].detail).unwrap();
    assert_eq!(detail["key"], "theme");
    assert!(detail["old_value"].is_null());
    assert_eq!(detail["new_value"], "dark");
    assert_eq!(detail["old_source"], "default");
    assert_eq!(detail["new_source"], "db");
}

#[laravel::test]
async fn a_delete_clears_the_override_and_restores_the_env_tier(app: Application) {
    app.put("/api/settings/live_spawn")
        .json(json!({ "value": "true" }))
        .await
        .assert_ok();

    let body = app.delete("/api/settings/live_spawn").await.assert_ok().json();
    assert_eq!(body["setting"]["source"], "env", "clear falls back to the env tier");
    assert_eq!(
        body["setting"]["value"], false,
        "the env tier's value (testing forces false)"
    );

    let changes = config_changes().await;
    assert_eq!(changes.len(), 2, "set + clear each audit");
    let clear_detail: Value = serde_json::from_str(&changes[1].detail).unwrap();
    assert_eq!(clear_detail["old_source"], "db");
    assert_eq!(clear_detail["new_source"], "env");
}

#[laravel::test]
async fn invalid_values_refuse_with_422(app: Application) {
    app.put("/api/settings/theme")
        .json(json!({ "value": "nope" }))
        .await
        .assert_status(422);

    app.put("/api/settings/heartbeat_timeout_seconds")
        .json(json!({ "value": "0" }))
        .await
        .assert_status(422);

    // The refusal stored nothing (D2: no state change on refusal).
    assert!(config_changes().await.is_empty());
    let listed = app.get("/api/settings").await.assert_ok().json();
    assert!(
        listed["settings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["source"] != "db")
    );
}

#[laravel::test]
async fn unknown_and_secret_keys_refuse_with_404(app: Application) {
    // Unknown key — including the reserved agent.* namespace (D6).
    app.put("/api/settings/not_a_key")
        .json(json!({ "value": "whatever" }))
        .await
        .assert_status(404);
    app.put("/api/settings/agent.avatar")
        .json(json!({ "value": "whatever" }))
        .await
        .assert_status(404);
    app.delete("/api/settings/not_a_key").await.assert_status(404);

    // Secret key (D5): 404 — not configurable, period — and nothing stored.
    app.put("/api/settings/opencode_password")
        .json(json!({ "value": "hunter2" }))
        .await
        .assert_status(404);
    app.delete("/api/settings/opencode_password").await.assert_status(404);
    assert!(config_changes().await.is_empty(), "refused writes never audit");

    let listed = app.get("/api/settings").await.assert_ok().json();
    let secret = listed["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["key"] == "opencode_password")
        .expect("the secret is listed");
    assert!(secret["value"].is_null(), "no value was stored or served");
}

#[laravel::test]
async fn the_settings_endpoints_follow_the_auth_contract(app: Application) {
    AgentTokenRepository
        .create(
            "settings-agent",
            SETTINGS_AGENT_TOKEN,
            vec![
                "settings:read".to_string(),
                "settings:write".to_string(),
                "actor:overseer-agent".to_string(),
            ],
        )
        .await
        .unwrap();
    AgentTokenRepository
        .create("read-only", READ_ONLY_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();

    // Invalid token ⇒ 401.
    app.get("/api/settings")
        .token("fake-test-token-never-issued-0000000000000000000000000000")
        .await
        .assert_status(401);

    // Insufficient scope ⇒ 403, no state change (D2 scenario).
    app.get("/api/settings").token(READ_ONLY_TOKEN).await.assert_status(403);
    app.put("/api/settings/theme")
        .token(READ_ONLY_TOKEN)
        .json(json!({ "value": "dark" }))
        .await
        .assert_status(403);
    app.delete("/api/settings/theme")
        .token(READ_ONLY_TOKEN)
        .await
        .assert_status(403);
    assert!(config_changes().await.is_empty(), "a 403 changes nothing");

    // The declared scopes work, and the agent's channel audits the write
    // (D9 scenario: an agent changes a setting).
    app.get("/api/settings").token(SETTINGS_AGENT_TOKEN).await.assert_ok();
    app.put("/api/settings/theme")
        .token(SETTINGS_AGENT_TOKEN)
        .json(json!({ "value": "light" }))
        .await
        .assert_ok();

    let changes = config_changes().await;
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].actor, "Overseer-Agent",
        "the token's channel audits the write"
    );
}
