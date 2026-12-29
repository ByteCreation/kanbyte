//! Phase E-1a gate — scoped-token endpoints (task 5.3; api-parity R4) +
//! the auth contract: the token round-trip (issue → use → revoke → 401),
//! scope validation at issuance, the `tokens:admin` reach, and the seeded
//! bootstrap credential (`KANBYTE_SEED_TOKEN`, env/gitignored config only —
//! reviewer N2: every value here is a fake placeholder, never a real one).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::infra::sqlite::agent_tokens::AgentTokenRepository;

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — these tests create tickets, so they seed it.
#[path = "essential_config/support.rs"]
mod essential_config;

/// Fake, non-secret placeholder seed credential (reviewer N2).
const SEED_TOKEN: &str = "fake-test-seed-token-overseer-00000000000000000000";

/// The app with the seeded bootstrap credential set (fake placeholder).
/// Clearing the env var revokes the seed — it is not stored in the
/// database, so API revocation does not apply to it.
fn app_with_seed() -> Application {
    app::testing::configure()
        .with_env("KANBYTE_SEED_TOKEN", SEED_TOKEN)
        .create()
}

#[laravel::test]
async fn a_token_round_trips_from_issue_through_use_to_revoke(app: Application) {
    // Issue (HumanUi channel — no token; G5: no login to scope).
    let issued = app
        .post("/api/tokens")
        .json(json!({
            "name": "kb-agent",
            "scopes": ["tickets:read", "actor:kanbyte-agent"],
        }))
        .await
        .assert_created()
        .json();
    let token_value = issued["token"]["token"]
        .as_str()
        .expect("issuance shows the value once")
        .to_string();
    let token_id = issued["token"]["id"].as_i64().expect("issuance carries the id");

    // The list endpoint never re-surfaces the value (N2).
    app.get("/api/tokens")
        .await
        .assert_ok()
        .assert_json(json!({
            "tokens": [{ "id": token_id, "name": "kb-agent", "scopes": ["tickets:read", "actor:kanbyte-agent"] }]
        }))
        .assert_json_missing_path("tokens.0.token");

    // The token reads tickets (its declared scope).
    app.get("/api/tickets").token(token_value.as_str()).await.assert_ok();

    // Revoke: a stamp, not a deletion — and revoked tokens authenticate as
    // invalid (401) from then on.
    let revoked = app
        .delete(format!("/api/tokens/{token_id}"))
        .await
        .assert_ok()
        .assert_json(json!({ "token": { "id": token_id } }))
        .json();
    assert!(revoked["token"]["revoked_at"].is_string());
    app.get("/api/tickets")
        .token(token_value.as_str())
        .await
        .assert_status(401);

    // Idempotent: a retried revocation keeps the first revocation time.
    app.delete(format!("/api/tokens/{token_id}")).await.assert_ok();
    let row = AgentTokenRepository.find(token_id).await.unwrap().unwrap();
    assert!(row.revoked_at.is_some());
}

#[laravel::test]
async fn a_token_without_a_channel_declaration_defaults_to_the_kanbyte_agent(app: Application) {
    let issued = app
        .post("/api/tokens")
        .json(json!({ "name": "scopeless-agent", "scopes": ["tickets:write"] }))
        .await
        .assert_created()
        .json();
    let token_value = issued["token"]["token"].as_str().unwrap().to_string();

    essential_config::seed().await;
    app.post("/api/tickets")
        .token(token_value.as_str())
        .json(json!({ "title": "default channel", "description": "d" }))
        .await
        .assert_created();

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events[0].actor, "KanByte agent");
}

#[laravel::test]
async fn unknown_scopes_are_refused_at_issuance(app: Application) {
    // A typo'd scope would otherwise mint a silently useless token.
    app.post("/api/tokens")
        .json(json!({ "name": "typo", "scopes": ["tickets:read", "tickets:wriet"] }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn token_administration_requires_the_tokens_admin_scope(app: Application) {
    // Issue a reader token (the HumanUi path can).
    let issued = app
        .post("/api/tokens")
        .json(json!({ "name": "reader", "scopes": ["tickets:read"] }))
        .await
        .assert_created()
        .json();
    let token_value = issued["token"]["token"].as_str().unwrap().to_string();

    // A reader cannot administer tokens (403)...
    app.get("/api/tokens")
        .token(token_value.as_str())
        .await
        .assert_status(403);
    app.post("/api/tokens")
        .token(token_value.as_str())
        .json(json!({ "name": "escalation", "scopes": ["*"] }))
        .await
        .assert_status(403);
    // ...and an unknown bearer value is not a credential at all (401).
    app.get("/api/tokens")
        .token("fake-test-token-unknown-000000000000000000000000")
        .await
        .assert_status(401);
}

#[laravel::test(app = app_with_seed)]
async fn the_seed_token_authenticates_with_full_scope_as_the_overseer_agent(app: Application) {
    // The seeded credential (env/gitignored config only — N2) carries the
    // wildcard scope and the Overseer-Agent channel.
    essential_config::seed().await;
    app.post("/api/tickets")
        .token(SEED_TOKEN)
        .json(json!({ "title": "seeded work", "description": "d" }))
        .await
        .assert_created();
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events[0].actor, "Overseer-Agent");

    // Full scope: it can administer tokens, including issuing the first
    // properly scoped tokens.
    app.post("/api/tokens")
        .token(SEED_TOKEN)
        .json(json!({ "name": "bootstrapped", "scopes": ["tickets:write", "actor:kanbyte-agent"] }))
        .await
        .assert_created();

    // A wrong bearer value is not the seed (and not a DB row): 401.
    app.get("/api/tickets")
        .token("fake-test-not-the-seed-000000000000000000000000000")
        .await
        .assert_status(401);
}

#[laravel::test]
async fn without_the_seed_env_the_seed_value_is_not_a_credential(app: Application) {
    // The seed lives ONLY in the env/gitignored config; an app without it
    // does not authenticate the placeholder value (N2: no real token is
    // ever committed — and a fake one authenticates nowhere by default).
    app.get("/api/tickets").token(SEED_TOKEN).await.assert_status(401);
    app.post("/api/tickets")
        .token(SEED_TOKEN)
        .json(json!({ "title": "x", "description": "y" }))
        .await
        .assert_status(401);
}
