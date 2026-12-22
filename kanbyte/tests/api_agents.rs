//! add-agent-registry task 4.2 — the agent registry + assign-agent parity
//! endpoints: feature tests for every branch — the registry listing/CRUD with
//! its `agent_registry_changed` audit (D2), the 404/422 refusals, the
//! assign-agent write path with its `agent_assigned` event (D3), the Done/
//! unknown guards (409/404), and the scoped-token auth contract (401/403).
//!
//! No-bearer requests resolve to the HumanUi channel with every scope (G5):
//! the settings Agents group and the board's Assign control write through the
//! SAME endpoints agents do — there is no human-only path (api-parity R4).

use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::application::event_log::EventLogService;
use app::domain::{Stage, TicketStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

/// Fake, non-secret placeholder tokens (reviewer N2 hygiene).
const AGENT_TOKEN: &str = "fake-test-token-agents-agent-00000000000000000";
const READ_ONLY_TOKEN: &str = "fake-test-token-agents-read-only-000000000000";

/// The `agent_registry_changed` events, oldest first.
async fn registry_events() -> Vec<app::infra::sqlite::events::StoredEvent> {
    EventLogService::new()
        .all_events()
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "agent_registry_changed")
        .collect()
}

/// The `agent_assigned` events for one ticket, oldest first.
async fn assignment_events(reference: &str) -> Vec<app::infra::sqlite::events::StoredEvent> {
    EventLogService::new()
        .events_for(reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "agent_assigned")
        .collect()
}

/// A plain active ticket (the assign target).
async fn plain_ticket(title: &str) -> String {
    TicketRepository
        .create(NewTicket {
            title: title.to_string(),
            description: "the assign test's ticket".to_string(),
            stage: Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap()
        .reference
}

/// A Done ticket, born terminal (the 409 guard's target).
async fn done_ticket() -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "finished".to_string(),
            description: String::new(),
            stage: Stage::Done,
            tags: vec![],
        })
        .await
        .unwrap();
    TicketRepository
        .set_status(&ticket.reference, TicketStatus::Done)
        .await
        .unwrap();
    ticket.reference
}

/// Register one agent through the service (the tests' fixture path — the
/// endpoint's own branches are tested separately).
async fn seed_agent(name: &str, role: &str, model: Option<&str>, icon: Option<&str>, enabled: bool) {
    app::application::agent_registry::AgentRegistryService::new()
        .create(
            app::application::agent_registry::NewAgent {
                name: name.to_string(),
                role: role.to_string(),
                model: model.map(str::to_string),
                icon: icon.map(str::to_string),
                enabled: Some(enabled),
            },
            app::domain::Actor::HumanUi,
        )
        .await
        .unwrap();
}

// --- The registry listing + CRUD (D1/D2) ------------------------------------

#[laravel::test]
async fn the_registry_endpoint_lists_every_entry(app: Application) {
    // Empty registry: an empty list, not an error.
    let body = app.get("/api/agents").await.assert_ok().json();
    assert_eq!(body["agents"].as_array().unwrap().len(), 0);

    seed_agent("ada", "the builder", Some("llama-local/qwen4"), Some("spark"), true).await;
    seed_agent("bo", "the reviewer", None, None, false).await;

    let body = app.get("/api/agents").await.assert_ok().json();
    let agents = body["agents"].as_array().unwrap();
    assert_eq!(
        agents.len(),
        2,
        "disabled entries stay listed (the settings group renders them)"
    );
    // Name order, and the D2 wire shape.
    assert_eq!(agents[0]["name"], "ada");
    assert_eq!(agents[0]["role"], "the builder");
    assert_eq!(agents[0]["model"], "llama-local/qwen4");
    assert_eq!(agents[0]["icon"], "spark");
    assert_eq!(agents[0]["enabled"], json!(true));
    assert_eq!(agents[1]["name"], "bo");
    assert!(agents[1]["model"].is_null());
    assert!(agents[1]["icon"].is_null());
    assert_eq!(agents[1]["enabled"], json!(false));
}

#[laravel::test]
async fn a_post_registers_an_agent_and_audits_it(app: Application) {
    let body = app
        .post("/api/agents")
        .json(json!({
            "name": "spec-writer",
            "role": "the spec author",
            "model": "llama-local/qwen4",
            "icon": "https://example.dev/agent.png"
        }))
        .await
        .assert_status(201)
        .json();
    assert_eq!(body["agent"]["name"], "spec-writer");
    assert_eq!(
        body["agent"]["enabled"],
        json!(true),
        "a new agent joins the pool by default"
    );

    // The audit (D2): one ticketless `agent_registry_changed` with the
    // request's actor channel and the full field set.
    let events = registry_events().await;
    assert_eq!(events.len(), 1);
    assert!(events[0].ticket_reference.is_empty(), "registry events are ticketless");
    assert_eq!(events[0].actor_channel(), Some(app::domain::Actor::HumanUi));
    let detail: Value = serde_json::from_str(&events[0].detail).unwrap();
    assert_eq!(detail["action"], "created");
    assert_eq!(detail["name"], "spec-writer");
    assert_eq!(detail["fields"]["role"], "the spec author");
    assert_eq!(detail["fields"]["model"], "llama-local/qwen4");
    assert_eq!(detail["fields"]["icon"], "https://example.dev/agent.png");
    assert_eq!(detail["fields"]["enabled"], json!(true));
}

#[laravel::test]
async fn a_duplicate_name_refuses_with_422(app: Application) {
    seed_agent("ada", "the builder", None, None, true).await;
    registry_events().await.len(); // baseline: the seed audited one

    let body = app
        .post("/api/agents")
        .json(json!({ "name": "ada", "role": "another role" }))
        .await
        .assert_status(422)
        .json();
    assert!(body["message"].as_str().unwrap().contains("unique"), "{}", body);

    // The refusal stored nothing and logged nothing (D2).
    assert_eq!(
        app.get("/api/agents").await.assert_ok().json()["agents"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(registry_events().await.len(), 1, "a refused create logs no event");
}

#[laravel::test]
async fn invalid_fields_refuse_with_422(app: Application) {
    // Empty name / whitespace name / over-long name.
    app.post("/api/agents")
        .json(json!({ "name": "", "role": "x" }))
        .await
        .assert_status(422);
    app.post("/api/agents")
        .json(json!({ "name": "two words", "role": "x" }))
        .await
        .assert_status(422);
    app.post("/api/agents")
        .json(json!({ "name": "x".repeat(65), "role": "x" }))
        .await
        .assert_status(422);
    // Empty role.
    app.post("/api/agents")
        .json(json!({ "name": "ada", "role": "" }))
        .await
        .assert_status(422);
    // The model pin must be a providerID/modelID string.
    app.post("/api/agents")
        .json(json!({ "name": "ada", "role": "x", "model": "no-slash" }))
        .await
        .assert_status(422);
    // Whitespace icon.
    app.post("/api/agents")
        .json(json!({ "name": "ada", "role": "x", "icon": "two words" }))
        .await
        .assert_status(422);

    assert_eq!(registry_events().await.len(), 0, "no refusal logged an event");
    assert_eq!(
        app.get("/api/agents").await.assert_ok().json()["agents"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[laravel::test]
async fn a_patch_merges_and_audits_the_changed_fields(app: Application) {
    seed_agent("ada", "the builder", None, None, true).await;
    registry_events().await.len(); // baseline

    // Merge-update: role + model written, icon untouched (absent).
    let body = app
        .patch("/api/agents/ada")
        .json(json!({ "role": "the reviewer", "model": "llama-local/qwen4" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(body["agent"]["role"], "the reviewer");
    assert_eq!(body["agent"]["model"], "llama-local/qwen4");
    assert!(body["agent"]["icon"].is_null());
    assert_eq!(body["agent"]["enabled"], json!(true), "untouched fields keep");

    // The audit carries the CHANGED fields only.
    let events = registry_events().await;
    assert_eq!(events.len(), 2);
    let detail: Value = serde_json::from_str(&events[1].detail).unwrap();
    assert_eq!(detail["action"], "updated");
    assert_eq!(detail["name"], "ada");
    assert_eq!(detail["fields"]["role"], "the reviewer");
    assert_eq!(detail["fields"]["model"], "llama-local/qwen4");
    assert!(detail["fields"].get("icon").is_none(), "unchanged fields are not noise");
    assert!(detail["fields"].get("enabled").is_none());

    // An empty model/icon string CLEARS the stored value (empty-clears).
    app.patch("/api/agents/ada")
        .json(json!({ "model": "", "icon": "" }))
        .await
        .assert_ok();
    let agents = app.get("/api/agents").await.assert_ok().json();
    assert!(agents["agents"][0]["model"].is_null());
    assert!(agents["agents"][0]["icon"].is_null());
}

#[laravel::test]
async fn a_patch_of_an_unknown_agent_refuses_with_404_and_no_event(app: Application) {
    let body = app
        .patch("/api/agents/nobody")
        .json(json!({ "role": "x" }))
        .await
        .assert_status(404)
        .json();
    assert!(body["message"].as_str().unwrap().contains("nobody"));
    assert_eq!(registry_events().await.len(), 0, "a refusal logs no event");
}

#[laravel::test]
async fn a_delete_removes_and_audits_and_an_unknown_404s_without_an_event(app: Application) {
    seed_agent("ada", "the builder", Some("llama-local/qwen4"), None, true).await;
    registry_events().await.len(); // baseline

    let body = app.delete("/api/agents/ada").await.assert_ok().json();
    assert_eq!(
        body["agent"]["name"], "ada",
        "the removed entry's fields ride the response"
    );

    // The audit: action removed, the FULL field set (the only record).
    let events = registry_events().await;
    assert_eq!(events.len(), 2);
    let detail: Value = serde_json::from_str(&events[1].detail).unwrap();
    assert_eq!(detail["action"], "removed");
    assert_eq!(detail["fields"]["role"], "the builder");
    assert_eq!(detail["fields"]["model"], "llama-local/qwen4");

    // Gone: the list is empty, and a second delete is a 404 WITHOUT an event
    // (the spec's refusal rule).
    assert_eq!(
        app.get("/api/agents").await.assert_ok().json()["agents"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    app.delete("/api/agents/ada").await.assert_status(404);
    assert_eq!(registry_events().await.len(), 2, "the unknown delete logged nothing");
}

// --- The auth contract (401/403) ---------------------------------------------

#[laravel::test]
async fn the_registry_endpoints_follow_the_auth_contract(app: Application) {
    AgentTokenRepository
        .create(
            "agents-agent",
            AGENT_TOKEN,
            vec![
                "agents:read".to_string(),
                "agents:write".to_string(),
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
    app.get("/api/agents")
        .token("fake-test-token-never-issued-0000000000000000000000000000")
        .await
        .assert_status(401);

    // Insufficient scope ⇒ 403, no state change.
    app.get("/api/agents").token(READ_ONLY_TOKEN).await.assert_status(403);
    app.post("/api/agents")
        .token(READ_ONLY_TOKEN)
        .json(json!({ "name": "ada", "role": "x" }))
        .await
        .assert_status(403);
    app.patch("/api/agents/ada")
        .token(READ_ONLY_TOKEN)
        .json(json!({ "role": "x" }))
        .await
        .assert_status(403);
    app.delete("/api/agents/ada")
        .token(READ_ONLY_TOKEN)
        .await
        .assert_status(403);
    assert!(registry_events().await.is_empty(), "a 403 changes nothing");

    // The declared scopes work, and the agent's channel audits the write.
    app.get("/api/agents").token(AGENT_TOKEN).await.assert_ok();
    app.post("/api/agents")
        .token(AGENT_TOKEN)
        .json(json!({ "name": "ada", "role": "the builder" }))
        .await
        .assert_status(201);
    let events = registry_events().await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].actor_channel(),
        Some(app::domain::Actor::OverseerAgent),
        "the token's declared channel audits the write"
    );
}

// --- The assign-agent endpoint (D3) ------------------------------------------

#[laravel::test]
async fn the_assign_agent_endpoint_sets_and_clears_the_assignment(app: Application) {
    seed_agent("ada", "the builder", None, None, true).await;
    let reference = plain_ticket("assign me").await;

    // Assign: the ticket carries the name; the event logs {agent, previous}.
    let body = app
        .post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(body["ticket"]["assigned_agent"], "ada");

    let events = assignment_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].actor_channel(), Some(app::domain::Actor::HumanUi));
    let detail: Value = serde_json::from_str(&events[0].detail).unwrap();
    assert_eq!(detail["agent"], "ada");
    assert!(detail["previous"].is_null(), "the first assignment had no previous");

    // Unassign (the empty string): the assignment clears, the event records
    // the transition both ways.
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "" }))
        .await
        .assert_ok();
    let ticket = app.get(format!("/api/tickets/{reference}")).await.assert_ok().json();
    assert!(ticket["ticket"]["assigned_agent"].is_null());
    let events = assignment_events(&reference).await;
    assert_eq!(events.len(), 2);
    let detail: Value = serde_json::from_str(&events[1].detail).unwrap();
    assert!(detail["agent"].is_null());
    assert_eq!(detail["previous"], "ada");

    // An ABSENT agent field unassigns too (the Option semantics).
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok();
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({}))
        .await
        .assert_ok();
    assert!(
        app.get(format!("/api/tickets/{reference}")).await.assert_ok().json()["ticket"]["assigned_agent"].is_null()
    );
}

#[laravel::test]
async fn assign_agent_is_idempotent_without_a_second_event(app: Application) {
    seed_agent("ada", "the builder", None, None, true).await;
    let reference = plain_ticket("idempotent assign").await;

    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok();
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok();

    assert_eq!(
        assignment_events(&reference).await.len(),
        1,
        "an unchanged assignment stands as-is (the soft-delete precedent)"
    );
}

#[laravel::test]
async fn assign_agent_refuses_unknown_ticket_unknown_agent_and_done(app: Application) {
    seed_agent("ada", "the builder", None, None, true).await;
    let reference = plain_ticket("guards").await;
    let done = done_ticket().await;

    // Unknown ticket ⇒ 404.
    app.post("/api/tickets/KB-999/assign-agent")
        .json(json!({ "agent": "ada" }))
        .await
        .assert_status(404);

    // Unknown agent ⇒ 404, nothing stored, no event.
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "nobody" }))
        .await
        .assert_status(404);
    let ticket = app.get(format!("/api/tickets/{reference}")).await.assert_ok().json();
    assert!(
        ticket["ticket"]["assigned_agent"].is_null(),
        "the refusal changed nothing"
    );
    assert!(assignment_events(&reference).await.is_empty());

    // Done ticket ⇒ 409 (terminal — the API's defense; no Done control renders).
    app.post(format!("/api/tickets/{done}/assign-agent"))
        .json(json!({ "agent": "ada" }))
        .await
        .assert_status(409);
    assert!(assignment_events(&done).await.is_empty());
}

#[laravel::test]
async fn assign_agent_follows_the_auth_contract(app: Application) {
    seed_agent("ada", "the builder", None, None, true).await;
    let reference = plain_ticket("auth assign").await;

    AgentTokenRepository
        .create(
            "write-agent",
            AGENT_TOKEN,
            vec!["tickets:write".to_string(), "actor:kanbyte-agent".to_string()],
        )
        .await
        .unwrap();
    AgentTokenRepository
        .create("read-only", READ_ONLY_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();

    // Insufficient scope ⇒ 403, no state change.
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .token(READ_ONLY_TOKEN)
        .json(json!({ "agent": "ada" }))
        .await
        .assert_status(403);
    assert!(assignment_events(&reference).await.is_empty());

    // The declared scope works; the agent's channel audits the event.
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .token(AGENT_TOKEN)
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok();
    let events = assignment_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].actor_channel(),
        Some(app::domain::Actor::KanByteAgent),
        "the token's channel (no declaration ⇒ KanByte agent; declared here)"
    );
}
