//! Phase E-1a gate — pipeline trigger endpoints (task 5.1;
//! pipeline-orchestration R1–R6; single-ticket lifecycle): the green-light
//! gate + the stage triggers (create-spec / create-tasks / go / brief-restart)
//! — every trigger moves the SAME ticket's stage in place — with the
//! dual-channel rule (R6): the Web UI path (no token ⇒ HumanUi) and the agent
//! API path (scoped token ⇒ its channel) produce identical state and event
//! shape, differing ONLY in the recorded actor.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::artifacts::ArtifactService;
use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::events::StoredEvent;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — the pipeline helpers create tickets.
#[path = "essential_config/support.rs"]
mod essential_config;

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-pipeline-agent-0000000000000000000";

/// A Done ticket, terminal on arrival (ticket-lifecycle).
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
        .set_status(ticket.reference(), TicketStatus::Done)
        .await
        .unwrap();
    ticket.reference().to_string()
}

/// Replaces every `KB-{n}` reference in an event detail with `<REF>` — the
/// parity comparison: the two paths mint different references, so the event
/// SHAPE is compared with references normalized (api-parity R2).
fn normalize_refs(detail: &str) -> String {
    let mut detail = detail.to_string();
    for n in 1..=20 {
        detail = detail.replace(&format!("KB-{n}"), "<REF>");
    }
    detail
}

/// Creates a Brief ticket through the API and returns its reference.
async fn create_brief(app: &Application, title: &str) -> String {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": title, "description": "brief for the pipeline test" }))
        .await
        .assert_created();
    "KB-1".to_string()
}

#[laravel::test]
async fn the_green_light_gate_records_the_event_and_is_idempotent(app: Application) {
    create_brief(&app, "gated work").await;

    // The UI path (no token ⇒ HumanUi — pipeline-orchestration R2).
    app.post("/api/tickets/KB-1/green-light")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "status": "green-lit" } }));

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 2); // ticket_created + the gate event
    assert_eq!(events[1].kind, "human_green_light");
    assert_eq!(events[1].actor, "human-UI");

    // Idempotent: a retry never duplicates the gate event.
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    assert_eq!(EventLogService::new().events_for("KB-1").await.unwrap().len(), 2);
}

#[laravel::test]
async fn create_spec_is_gated_without_the_human_green_light(app: Application) {
    create_brief(&app, "ungated work").await;

    // Without the gate: refused (422) AND a refusal event is logged
    // (pipeline-orchestration R2 — gated stops are never auto-recovered).
    app.post("/api/tickets/KB-1/create-spec").await.assert_status(422);

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 2); // ticket_created + the refusal event
    assert_eq!(events[1].kind, "stage_action_refused");
    assert_eq!(events[1].actor, "human-UI");

    // With the gate: the SAME ticket advances to the Spec stage in place
    // (single-ticket lifecycle — no successor ticket, nothing closed).
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "spec", "status": "pending" } }));

    let ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(ticket.stage, Stage::Spec);
    assert_eq!(ticket.status, TicketStatus::Pending);
}

#[laravel::test]
async fn the_ticket_advances_from_brief_through_tasks_execution(app: Application) {
    create_brief(&app, "pipeline work").await;
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "spec", "status": "pending" } }));
    app.post("/api/tickets/KB-1/create-tasks")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "tasks", "status": "pending" } }));

    // `go` starts the Tasks stage's execution (board-ui R3).
    app.post("/api/tickets/KB-1/go")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));

    // The ticket carries the execution event.
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert!(events.iter().any(|event| event.kind == "stage_triggered"));
}

#[laravel::test]
async fn brief_restart_resets_the_ticket_to_brief_seeded_with_learnings(app: Application) {
    create_brief(&app, "restart source").await;
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();

    // The Brief action (ticket-lifecycle): the SAME ticket RESETS to the
    // Brief stage, a fresh Brief artifact version carries the learnings, and
    // the full history (events + versioned artifacts) is preserved — no new
    // ticket is created.
    app.post("/api/tickets/KB-1/brief-restart")
        .json(json!({ "learnings": "the auth flow needs refresh tokens" }))
        .await
        .assert_created()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "brief", "status": "pending" } }));

    let restart = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(restart.stage, Stage::Brief);
    assert_eq!(restart.status, TicketStatus::Pending);
    assert_eq!(restart.title, "restart source");

    // The learnings land as a fresh Brief artifact version (the original
    // versions stay readable — append-only).
    let versions = ArtifactService::new().versions("KB-1", Stage::Brief).await.unwrap();
    assert_eq!(versions.len(), 1);
    assert!(versions[0].content().contains("the auth flow needs refresh tokens"));

    // The history is preserved on the one ticket: creation, the gate, the
    // spec advancement, and the restart trigger all remain.
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert!(events.iter().any(|event| event.kind == "ticket_created"));
    assert!(events.iter().any(|event| event.kind == "human_green_light"));
    assert!(events.iter().any(|event| event.kind == "stage_triggered"));
    assert!(
        events
            .iter()
            .any(|event| event.detail.contains("brief restart triggered"))
    );
}

#[laravel::test]
async fn done_tickets_refuse_every_trigger(app: Application) {
    let done = done_ticket().await;
    // Done is terminal (ticket-lifecycle): no trigger is accepted.
    app.post(format!("/api/tickets/{done}/green-light"))
        .await
        .assert_status(409);
    app.post(format!("/api/tickets/{done}/create-spec"))
        .await
        .assert_status(409);
    app.post(format!("/api/tickets/{done}/go")).await.assert_status(409);
    app.post(format!("/api/tickets/{done}/brief-restart"))
        .json(json!({ "learnings": "x" }))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn the_ui_and_agent_paths_produce_identical_pipeline_events(app: Application) {
    AgentTokenRepository
        .create(
            "kb-agent",
            AGENT_TOKEN,
            vec![
                "tickets:write".to_string(),
                "pipeline:trigger".to_string(),
                "actor:kanbyte-agent".to_string(),
            ],
        )
        .await
        .unwrap();

    essential_config::seed().await;

    // Ticket A — the UI path (no token ⇒ HumanUi).
    app.post("/api/tickets")
        .json(json!({ "title": "parity A", "description": "via the UI path", "tags": ["parity"] }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();

    // Ticket B — the agent API path (scoped token ⇒ Kanbyte agent), identical
    // input on equivalent state.
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({ "title": "parity A", "description": "via the UI path", "tags": ["parity"] }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-2/green-light")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/create-spec")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/create-tasks")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();

    // Identical resulting state (modulo the minted references)...
    let ui = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    let agent = TicketRepository.find_by_reference("KB-2").await.unwrap().unwrap();
    assert_eq!(ui.stage, agent.stage);
    assert_eq!(ui.status, agent.status);
    // The stage triggers never churn the title (the reference is fixed), so
    // every reference in a detail normalizes to the same shape.
    assert_eq!(normalize_refs(&ui.title), normalize_refs(&agent.title));

    // ...and identical event shape with only the actor differing
    // (api-parity R2/R4: the ONLY difference is the recorded channel).
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events: Vec<&StoredEvent> = all.iter().filter(|event| event.actor == "human-UI").collect();
    let agent_events: Vec<&StoredEvent> = all.iter().filter(|event| event.actor == "KanByte agent").collect();
    assert!(!ui_events.is_empty());
    assert_eq!(ui_events.len(), agent_events.len());
    for (ui, agent) in ui_events.iter().zip(agent_events.iter()) {
        assert_eq!(ui.kind, agent.kind);
        assert_eq!(normalize_refs(&ui.detail), normalize_refs(&agent.detail));
    }
}
