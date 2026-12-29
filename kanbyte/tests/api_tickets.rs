//! Phase E-1a gate — ticket resource endpoints (task 5.1): create/list/get/
//! update/soft-delete/restore + the review-prompt channel, with the auth
//! contract (invalid 401 / insufficient scope 403) and the parity invariant
//! (api-parity R2/R4: the UI path and the agent API path yield identical
//! state + event shape, ONLY the actor field differing).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::events::StoredEvent;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — these tests create tickets, so they seed it.
#[path = "essential_config/support.rs"]
mod essential_config;

/// Fake, non-secret placeholder token values (reviewer N2).
const KANBYTE_AGENT_TOKEN: &str = "fake-test-token-kanbyte-agent-00000000000000000000000000";
const READ_ONLY_TOKEN: &str = "fake-test-token-read-only-000000000000000000000000000";

/// A token row with the given scopes (the auth middleware reads it).
async fn token_row(name: &str, token: &str, scopes: Vec<&str>) {
    AgentTokenRepository
        .create(name, token, scopes.into_iter().map(String::from).collect())
        .await
        .unwrap();
}

/// A Done ticket, born terminal (ticket-lifecycle R5).
async fn done_ticket() -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "finished work".to_string(),
            description: String::new(),
            stage: Stage::Done,
            tags: vec![],
        })
        .await
        .unwrap();
    TicketRepository
        .set_status(ticket.reference(), TicketStatus::Done)
        .await
        .unwrap();
    ticket.reference().to_string()
}

/// Replaces every `KB-{n}` reference in an event detail with `<REF>` — the
/// parity comparison: two chains mint different references, so the event
/// SHAPE is compared with references normalized (api-parity R2: identical
/// event-log shape, only the actor differing).
fn normalize_refs(detail: &str) -> String {
    let mut detail = detail.to_string();
    for n in 1..=20 {
        detail = detail.replace(&format!("KB-{n}"), "<REF>");
    }
    detail
}

/// (kind, normalized detail, actor) per event — the parity projection.
fn event_shape(events: &[StoredEvent]) -> Vec<(String, String, String)> {
    events
        .iter()
        .map(|event| (event.kind.clone(), normalize_refs(&event.detail), event.actor.clone()))
        .collect()
}

#[laravel::test]
async fn the_ui_path_creates_lists_and_shows_tickets(app: Application) {
    essential_config::seed().await;
    // No bearer token ⇒ the HumanUi channel (gap G5: single user, no login).
    app.post("/api/tickets")
        .json(json!({
            "title": "auth refactor",
            "description": "refactor the auth flow",
            "tags": ["auth"],
        }))
        .await
        .assert_created()
        .assert_json(json!({
            "ticket": {
                "reference": "KB-1",
                "stage": "brief",
                "status": "pending",
                "tags": ["auth"],
            }
        }));

    app.get("/api/tickets")
        .await
        .assert_ok()
        .assert_json(json!({ "tickets": [{ "reference": "KB-1" }] }));

    app.get("/api/tickets/KB-1")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "db_id": 1, "reference": "KB-1" } }));

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "ticket_created");
    assert_eq!(events[0].actor, "human-UI");
}

#[laravel::test]
async fn an_agent_token_creates_tickets_with_its_channel(app: Application) {
    token_row(
        "kb-agent",
        KANBYTE_AGENT_TOKEN,
        vec!["tickets:write", "actor:kanbyte-agent"],
    )
    .await;

    essential_config::seed().await;
    app.post("/api/tickets")
        .token(KANBYTE_AGENT_TOKEN)
        .json(json!({ "title": "agent-created", "description": "from the Kanbyte agent" }))
        .await
        .assert_created();

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events[0].actor, "KanByte agent");
}

#[laravel::test]
async fn the_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    token_row(
        "kb-agent",
        KANBYTE_AGENT_TOKEN,
        vec!["tickets:write", "actor:kanbyte-agent"],
    )
    .await;

    // The same action via both paths on equivalent state.
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "parity work", "description": "via the UI path", "tags": ["parity"] }))
        .await
        .assert_created();
    app.post("/api/tickets")
        .token(KANBYTE_AGENT_TOKEN)
        .json(json!({ "title": "parity work", "description": "via the UI path", "tags": ["parity"] }))
        .await
        .assert_created();

    // Identical resulting state...
    let ui_ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    let agent_ticket = TicketRepository.find_by_reference("KB-2").await.unwrap().unwrap();
    assert_eq!(ui_ticket.stage, agent_ticket.stage);
    assert_eq!(ui_ticket.status, agent_ticket.status);
    assert_eq!(ui_ticket.title, agent_ticket.title);
    assert_eq!(ui_ticket.tags, agent_ticket.tags);

    // ...and identical event shape with only the actor differing.
    let ui_events = EventLogService::new().events_for("KB-1").await.unwrap();
    let agent_events = EventLogService::new().events_for("KB-2").await.unwrap();
    assert_eq!(
        event_shape(&ui_events),
        vec![(
            "ticket_created".to_string(),
            "Brief ticket <REF> created".to_string(),
            "human-UI".to_string()
        )]
    );
    assert_eq!(
        event_shape(&agent_events),
        vec![(
            "ticket_created".to_string(),
            "Brief ticket <REF> created".to_string(),
            "KanByte agent".to_string()
        )]
    );
}

#[laravel::test]
async fn update_changes_content_and_respects_the_guards(app: Application) {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "old title", "description": "old" }))
        .await
        .assert_created();

    app.patch("/api/tickets/KB-1")
        .json(json!({ "title": "new title", "tags": ["updated"] }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ticket": { "title": "new title", "status": "pending", "tags": ["updated"] }
        }));
    // The description kept its stored value (only Some fields are written).
    app.get("/api/tickets/KB-1")
        .await
        .assert_json(json!({ "ticket": { "description": "old" } }));

    // An empty update is refused.
    app.patch("/api/tickets/KB-1").json(json!({})).await.assert_status(422);

    // Done is terminal; inactive tickets restore first.
    let done = done_ticket().await;
    app.patch(format!("/api/tickets/{done}"))
        .json(json!({ "title": "no" }))
        .await
        .assert_status(409);

    app.delete("/api/tickets/KB-1").await.assert_ok();
    app.patch("/api/tickets/KB-1")
        .json(json!({ "title": "no" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn confirmed_soft_delete_is_idempotent_and_restore_returns_active(app: Application) {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "doomed", "description": "d" }))
        .await
        .assert_created();

    // The endpoint takes the confirmed action (the UI popup is client-side).
    app.delete("/api/tickets/KB-1")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "status": "inactive" } }));

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 2); // ticket_created + the delete event
    assert_eq!(events[1].kind, "ticket_soft_deleted");
    assert_eq!(events[1].actor, "human-UI");

    // Idempotent: a retried delete never duplicates the event.
    app.delete("/api/tickets/KB-1").await.assert_ok();
    assert_eq!(EventLogService::new().events_for("KB-1").await.unwrap().len(), 2);

    // Restore: back to active + a restore event.
    app.post("/api/tickets/KB-1/restore")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "status": "pending" } }));
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[2].kind, "ticket_restored");

    // Restoring an active ticket is refused.
    app.post("/api/tickets/KB-1/restore").await.assert_status(409);

    // Done is terminal — no delete accepted on it.
    let done = done_ticket().await;
    app.delete(format!("/api/tickets/{done}")).await.assert_status(409);
}

#[laravel::test]
async fn the_review_prompt_channel_logs_the_message(app: Application) {
    token_row(
        "kb-agent",
        KANBYTE_AGENT_TOKEN,
        vec!["tickets:write", "actor:kanbyte-agent"],
    )
    .await;

    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "review me", "description": "d" }))
        .await
        .assert_created();

    app.post("/api/tickets/KB-1/review-prompt")
        .token(KANBYTE_AGENT_TOKEN)
        .json(json!({ "message": "please tighten the spec" }))
        .await
        .assert_ok();

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 2); // ticket_created + the prompt event
    assert_eq!(events[1].kind, "message_injected");
    assert_eq!(events[1].actor, "KanByte agent");
    assert_eq!(
        events[1].detail,
        "review prompt to the owning Kanbyte agent: please tighten the spec"
    );

    // Done is terminal.
    let done = done_ticket().await;
    app.post(format!("/api/tickets/{done}/review-prompt"))
        .json(json!({ "message": "x" }))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn auth_rejects_invalid_tokens_and_insufficient_scopes(app: Application) {
    token_row("reader", READ_ONLY_TOKEN, vec!["tickets:read"]).await;

    // Invalid token ⇒ 401.
    app.get("/api/tickets")
        .token("fake-test-token-that-was-never-issued-0000000000000000")
        .await
        .assert_status(401);
    app.post("/api/tickets")
        .token("fake-test-token-that-was-never-issued-0000000000000000")
        .json(json!({ "title": "x", "description": "y" }))
        .await
        .assert_status(401);

    // Insufficient scope ⇒ 403 (a read-only token cannot create).
    app.post("/api/tickets")
        .token(READ_ONLY_TOKEN)
        .json(json!({ "title": "x", "description": "y" }))
        .await
        .assert_status(403);

    // The read scope still reads.
    app.get("/api/tickets").token(READ_ONLY_TOKEN).await.assert_ok();
}

#[laravel::test]
async fn unknown_tickets_are_404(app: Application) {
    app.get("/api/tickets/KB-999").await.assert_status(404);
    app.get("/api/tickets/KB-999/history").await.assert_status(404);
}
