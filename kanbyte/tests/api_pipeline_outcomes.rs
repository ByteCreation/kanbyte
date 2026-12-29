//! Phase E-1b gate — pipeline outcome endpoints (task 5.1;
//! pipeline-orchestration R3/R4; single-ticket lifecycle): review-outcome +
//! test-outcome (advance and rework branches) and the execution-complete
//! auto-advance driver — the agent API surface that drives the ONE ticket past
//! Review/Test to Done, with the dual-channel rule (R6): identical state +
//! event shape, ONLY the recorded actor differing between the UI path (no
//! token ⇒ HumanUi) and the agent API path (scoped token ⇒ its channel).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketStatus, TodoStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::events::StoredEvent;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — the outcome helpers create tickets.
#[path = "essential_config/support.rs"]
mod essential_config;

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-outcome-agent-0000000000000000000000000";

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

/// Replaces every `KB-{n}` reference and `todo-{n}` id in an event detail
/// with a placeholder — the parity comparison: the two tickets mint different
/// references and todo ids, so the event SHAPE is compared with them
/// normalized (api-parity R2).
fn normalize_refs(detail: &str) -> String {
    let mut detail = detail.to_string();
    // Descending so KB-10/KB-20 are replaced before KB-1/KB-2 (ascending
    // would leave a stray digit behind: "KB-10" → "<REF>0").
    for n in (1..=20).rev() {
        detail = detail.replace(&format!("KB-{n}"), "<REF>");
        detail = detail.replace(&format!("todo-{n}"), "<TODO>");
    }
    detail
}

/// The one ticket through Brief → Spec → Tasks (green-lit), with the Tasks
/// execution started — all IN PLACE on KB-1 (single-ticket lifecycle).
async fn ticket_to_started_tasks(app: &Application) {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "outcome work", "description": "d" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();
    app.post("/api/tickets/KB-1/go").await.assert_ok();
}

/// `count` todos on the ticket's `stage` artifact (find-or-create — a ticket
/// owns one artifact per stage); returns their ids.
async fn todos_on(reference: &str, stage: Stage, count: usize) -> Vec<String> {
    let artifact = match ArtifactRepository
        .find_by_ticket_and_stage(reference, stage)
        .await
        .unwrap()
    {
        Some(artifact) => artifact,
        None => ArtifactRepository.create(reference, stage).await.unwrap(),
    };
    let mut ids = Vec::new();
    for _ in 0..count {
        let todo = TodoRepository.create(artifact.db_id).await.unwrap();
        ids.push(todo.id.as_str().to_string());
    }
    ids
}

/// Completes every todo on the ticket's Tasks artifact and reports execution
/// complete — the engine auto-triggers Review IN PLACE: KB-1, Review, Pending.
async fn complete_tasks_and_advance(app: &Application) {
    let ids = todos_on("KB-1", Stage::Tasks, 2).await;
    for id in &ids {
        app.patch(format!("/api/todos/{id}/status"))
            .json(json!({ "status": "in-progress" }))
            .await
            .assert_ok();
        app.patch(format!("/api/todos/{id}/status"))
            .json(json!({ "status": "complete" }))
            .await
            .assert_ok();
    }
    app.post("/api/tickets/KB-1/execution-complete")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "review", "status": "pending" } }));
}

/// The one ticket through the auto-advanced, Pending Review stage.
async fn ticket_to_review(app: &Application) {
    ticket_to_started_tasks(app).await;
    complete_tasks_and_advance(app).await;
}

#[laravel::test]
async fn the_review_outcome_advance_moves_the_ticket_to_test(app: Application) {
    ticket_to_review(&app).await;

    // Advance: the SAME ticket moves to the Test stage in place, with the
    // deciding actor's channel on every event (pipeline-orchestration R3/R6).
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "test", "status": "pending" } }));

    let ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(ticket.stage, Stage::Test);
    assert_eq!(ticket.status, TicketStatus::Pending);
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1, "no successor is minted");

    let events = EventLogService::new().all_events().await.unwrap();
    let kinds: Vec<&str> = events.iter().map(|event| event.kind.as_str()).collect();
    assert!(kinds.contains(&"stage_triggered"));
    // The outcome transition's events carry the request's actor (human-UI).
    let outcome_events: Vec<&StoredEvent> = events
        .iter()
        .filter(|event| event.detail.contains("Test stage triggered"))
        .collect();
    assert!(!outcome_events.is_empty());
    assert!(outcome_events.iter().all(|event| event.actor == "human-UI"));
}

#[laravel::test]
async fn the_review_outcome_rework_steps_the_ticket_back_to_tasks_with_lineage_todos(app: Application) {
    ticket_to_review(&app).await;

    // The review findings: record-only todos on the ticket's Review artifact
    // (the artifacts-and-todos R3 shape — display-only until they cause rework).
    let findings = todos_on("KB-1", Stage::Review, 1).await;
    TodoRepository
        .set_status(&findings[0], TodoStatus::RecordOnly)
        .await
        .unwrap();

    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({
            "outcome": "rework",
            "summary": "the spec gaps found in review",
            "findings": [findings[0]],
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "tasks", "status": "in-progress" } }));

    // The step-back seeds the Tasks artifact with the summary (append-only —
    // the artifact's first version here)...
    let versions = ArtifactRepository
        .find_by_ticket_and_stage("KB-1", Stage::Tasks)
        .await
        .unwrap()
        .unwrap()
        .versions;
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].content(), "the spec gaps found in review");

    // ...and every finding gains a lineage-linked todo on the stepped-back
    // ticket (artifacts-and-todos R7).
    let rework_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.lineage_todo_id.as_deref() == Some(findings[0].as_str()))
        .collect();
    assert_eq!(rework_todos.len(), 1);

    // The step-back event carries the deciding actor; one ticket throughout.
    let ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(ticket.stage, Stage::Tasks);
    assert_eq!(ticket.status, TicketStatus::InProgress);
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);
    let events = EventLogService::new().all_events().await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "stage_triggered" && event.actor == "human-UI")
    );
}

#[laravel::test]
async fn the_test_outcome_advance_moves_the_ticket_to_the_terminal_done_stage(app: Application) {
    ticket_to_review(&app).await;
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // Advance: the SAME ticket lands Done — terminal on arrival (ticket-lifecycle).
    app.post("/api/tickets/KB-1/test-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "done", "status": "done" } }));

    let ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert!(ticket.is_terminal());
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);
}

#[laravel::test]
async fn the_test_outcome_rework_steps_the_ticket_back_to_tasks_with_lineage_todos(app: Application) {
    ticket_to_review(&app).await;
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // The failed-test findings on the ticket's Test artifact.
    let findings = todos_on("KB-1", Stage::Test, 1).await;
    TodoRepository
        .set_status(&findings[0], TodoStatus::RecordOnly)
        .await
        .unwrap();

    app.post("/api/tickets/KB-1/test-outcome")
        .json(json!({
            "outcome": "rework",
            "summary": "the failed-test gaps",
            "findings": [findings[0]],
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "tasks", "status": "in-progress" } }));

    let rework_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.lineage_todo_id.as_deref() == Some(findings[0].as_str()))
        .collect();
    assert_eq!(rework_todos.len(), 1);

    let events = EventLogService::new().all_events().await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "stage_triggered" && event.actor == "human-UI")
    );
}

#[laravel::test]
async fn execution_complete_refuses_while_todos_are_incomplete_then_auto_advances(app: Application) {
    ticket_to_started_tasks(&app).await;
    let ids = todos_on("KB-1", Stage::Tasks, 2).await;

    // Incomplete execution: refused (422) AND a refusal event is logged
    // (pipeline-orchestration R4 — the engine enforces the precondition).
    app.post("/api/tickets/KB-1/execution-complete")
        .await
        .assert_status(422);
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "stage_action_refused" && event.actor == "human-UI")
    );

    // Complete the list: the auto-advance driver triggers Review IN PLACE with
    // actor `auto` (the whole transition carries the auto channel — R4).
    for id in &ids {
        app.patch(format!("/api/todos/{id}/status"))
            .json(json!({ "status": "complete" }))
            .await
            .assert_ok();
    }
    app.post("/api/tickets/KB-1/execution-complete")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "review", "status": "pending" } }));

    let review_events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert!(
        review_events
            .iter()
            .any(|event| event.kind == "stage_triggered" && event.actor == "auto")
    );
}

#[laravel::test]
async fn done_tickets_refuse_the_outcome_endpoints(app: Application) {
    let done = done_ticket().await;
    // Done is terminal (ticket-lifecycle): no outcome is accepted.
    app.post(format!("/api/tickets/{done}/review-outcome"))
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_status(409);
    app.post(format!("/api/tickets/{done}/test-outcome"))
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_status(409);
    app.post(format!("/api/tickets/{done}/execution-complete"))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn wrong_stage_tickets_refuse_the_outcome_endpoints(app: Application) {
    essential_config::seed().await;
    // A Brief ticket: no review/test outcome, no execution phase.
    app.post("/api/tickets")
        .json(json!({ "title": "brief only", "description": "d" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_status(422);
    app.post("/api/tickets/KB-1/test-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_status(422);
    app.post("/api/tickets/KB-1/execution-complete")
        .await
        .assert_status(422);
}

#[laravel::test]
async fn invalid_outcomes_refuse(app: Application) {
    ticket_to_review(&app).await;

    // Unknown outcome ⇒ 422.
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "maybe" }))
        .await
        .assert_status(422);

    // Rework without a summary ⇒ 422 (the summary seeds the Tasks artifact).
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "rework", "findings": ["todo-1"] }))
        .await
        .assert_status(422);

    // Rework without findings ⇒ 422 (a stepped-back ticket MUST carry new
    // todos — the engine enforces it). close-e2e-flow-divergences D1: the
    // refusal is ALSO audited — `stage_action_refused` on the ticket, naming
    // the reason — and the state stands (no step-back happens).
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "rework", "summary": "gaps" }))
        .await
        .assert_status(422);
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    let refusals: Vec<_> = events
        .iter()
        .filter(|event| event.kind == "stage_action_refused")
        .collect();
    assert_eq!(refusals.len(), 1, "the rework refusal is audited exactly once");
    assert!(
        refusals[0].detail.contains("requires at least one finding todo"),
        "the refusal names the reason: {}",
        refusals[0].detail
    );
    let ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(ticket.stage, Stage::Review, "the refusal left the state unchanged");
    assert_eq!(ticket.status, TicketStatus::Pending);
    assert_eq!(
        TicketRepository.all().await.unwrap().len(),
        1,
        "no extra ticket is born"
    );

    // The TEST-outcome branch audits the same refusal — the single choke
    // point covers both branches (close-e2e-flow-divergences D1): advance to
    // the Test stage, rework without findings ⇒ 422 + event on KB-1.
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();
    app.post("/api/tickets/KB-1/test-outcome")
        .json(json!({ "outcome": "rework", "summary": "gaps" }))
        .await
        .assert_status(422);
    let test_events = EventLogService::new().events_for("KB-1").await.unwrap();
    let test_refusals: Vec<_> = test_events
        .iter()
        .filter(|event| event.kind == "stage_action_refused")
        .collect();
    assert_eq!(test_refusals.len(), 2, "the test-branch refusal is audited too");
    assert!(
        test_refusals[1].detail.contains("requires at least one finding todo"),
        "the refusal names the reason: {}",
        test_refusals[1].detail
    );
    let ticket = TicketRepository.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(ticket.stage, Stage::Test, "the refusal left the state unchanged");
    assert_eq!(ticket.status, TicketStatus::Pending);
}

#[laravel::test]
async fn the_ui_and_agent_paths_produce_identical_outcome_events(app: Application) {
    AgentTokenRepository
        .create(
            "kb-agent",
            AGENT_TOKEN,
            vec![
                "tickets:write".to_string(),
                "todos:write".to_string(),
                "pipeline:trigger".to_string(),
                "actor:kanbyte-agent".to_string(),
            ],
        )
        .await
        .unwrap();

    // Ticket A — the UI path (no token ⇒ HumanUi) through a review outcome.
    ticket_to_review(&app).await;
    app.post("/api/tickets/KB-1/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // Ticket B — the agent API path (scoped token ⇒ Kanbyte agent), identical
    // input on equivalent state: the SECOND ticket (KB-1 was ticket A's), one
    // reference walking the same in-place stages.
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({ "title": "outcome work", "description": "d" }))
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
    app.post("/api/tickets/KB-2/go").token(AGENT_TOKEN).await.assert_ok();
    let ids = todos_on("KB-2", Stage::Tasks, 2).await;
    for id in &ids {
        app.patch(format!("/api/todos/{id}/status"))
            .token(AGENT_TOKEN)
            .json(json!({ "status": "in-progress" }))
            .await
            .assert_ok();
        app.patch(format!("/api/todos/{id}/status"))
            .token(AGENT_TOKEN)
            .json(json!({ "status": "complete" }))
            .await
            .assert_ok();
    }
    app.post("/api/tickets/KB-2/execution-complete")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/review-outcome")
        .token(AGENT_TOKEN)
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // Identical event shape with only the actor differing (api-parity R2/R4).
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
