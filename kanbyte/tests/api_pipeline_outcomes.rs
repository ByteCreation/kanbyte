//! Phase E-1b gate — pipeline outcome endpoints (task 5.1;
//! pipeline-orchestration R3/R4): review-outcome + test-outcome (advance and
//! rework branches) and the execution-complete auto-advance driver — the
//! agent API surface that drives the pipeline past Review/Test to Done, with
//! the dual-channel rule (R6): identical state + event shape, ONLY the
//! recorded actor differing between the UI path (no token ⇒ HumanUi) and the
//! agent API path (scoped token ⇒ its channel).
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

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-outcome-agent-0000000000000000000000000";

/// A Done ticket, born terminal (ticket-lifecycle R5).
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
/// with a placeholder — the parity comparison: two chains mint different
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

/// The chain Brief → Spec → Tasks (green-lit), with the Tasks execution
/// started. References are deterministic: KB-1 Brief, KB-2 Spec, KB-3 Tasks.
async fn chain_to_started_tasks(app: &Application) {
    app.post("/api/tickets")
        .json(json!({ "title": "outcome work", "description": "d" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-2/create-tasks").await.assert_ok();
    app.post("/api/tickets/KB-3/go").await.assert_ok();
}

/// `count` todos on the ticket's artifact; returns their ids.
async fn todos_on(reference: &str, stage: Stage, count: usize) -> Vec<String> {
    let artifact = ArtifactRepository.create(reference, stage).await.unwrap();
    let mut ids = Vec::new();
    for _ in 0..count {
        let todo = TodoRepository.create(artifact.db_id).await.unwrap();
        ids.push(todo.id.as_str().to_string());
    }
    ids
}

/// Completes every todo on the Tasks ticket (KB-3) and reports execution
/// complete — the engine auto-triggers Review: KB-4, Pending.
async fn complete_tasks_and_advance(app: &Application) {
    let ids = todos_on("KB-3", Stage::Tasks, 2).await;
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
    app.post("/api/tickets/KB-3/execution-complete")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-4", "stage": "review", "status": "pending" } }));
}

/// The chain through a generated, Pending Review ticket (KB-4).
async fn chain_to_review(app: &Application) {
    chain_to_started_tasks(app).await;
    complete_tasks_and_advance(app).await;
}

#[laravel::test]
async fn the_review_outcome_advance_generates_the_test_ticket(app: Application) {
    chain_to_review(&app).await;

    // Advance: the Test ticket generates and the Review ticket closes, with
    // the deciding actor's channel on every event (pipeline-orchestration R3/R6).
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-5", "stage": "test", "status": "pending" } }));

    let review = TicketRepository.find_by_reference("KB-4").await.unwrap().unwrap();
    assert_eq!(review.status, TicketStatus::Closed);

    let events = EventLogService::new().all_events().await.unwrap();
    let kinds: Vec<&str> = events.iter().map(|event| event.kind.as_str()).collect();
    assert!(kinds.contains(&"stage_triggered"));
    assert!(kinds.contains(&"ticket_closed"));
    // The outcome transition's events carry the request's actor (human-UI).
    let outcome_events: Vec<&StoredEvent> = events
        .iter()
        .filter(|event| event.detail.contains("Test stage triggered") || event.detail.contains("generated from KB-4"))
        .collect();
    assert!(!outcome_events.is_empty());
    assert!(outcome_events.iter().all(|event| event.actor == "human-UI"));
}

#[laravel::test]
async fn the_review_outcome_rework_generates_a_lineage_linked_tasks_ticket(app: Application) {
    chain_to_review(&app).await;

    // The review findings: record-only todos on the Review ticket (the
    // artifacts-and-todos R3 shape — display-only until they cause rework).
    let findings = todos_on("KB-4", Stage::Review, 1).await;
    TodoRepository
        .set_status(&findings[0], TodoStatus::RecordOnly)
        .await
        .unwrap();

    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({
            "outcome": "rework",
            "summary": "the spec gaps found in review",
            "findings": [findings[0]],
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-5", "stage": "tasks", "status": "pending" } }));

    // The rework artifact is seeded with the summary (append-only v1)...
    let versions = ArtifactRepository
        .find_by_ticket("KB-5")
        .await
        .unwrap()
        .unwrap()
        .versions;
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].content(), "the spec gaps found in review");

    // ...and every finding gains a lineage-linked todo on the rework ticket
    // (artifacts-and-todos R7).
    let rework_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.lineage_todo_id.as_deref() == Some(findings[0].as_str()))
        .collect();
    assert_eq!(rework_todos.len(), 1);

    // The Review ticket closed; the rework event carries the deciding actor.
    let review = TicketRepository.find_by_reference("KB-4").await.unwrap().unwrap();
    assert_eq!(review.status, TicketStatus::Closed);
    let events = EventLogService::new().all_events().await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "rework_ticket_created" && event.actor == "human-UI")
    );
}

#[laravel::test]
async fn the_test_outcome_advance_generates_the_terminal_done_ticket(app: Application) {
    chain_to_review(&app).await;
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // Advance: the Done ticket — born terminal (ticket-lifecycle R5).
    app.post("/api/tickets/KB-5/test-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-6", "stage": "done", "status": "done" } }));

    let test = TicketRepository.find_by_reference("KB-5").await.unwrap().unwrap();
    assert_eq!(test.status, TicketStatus::Closed);
    let done = TicketRepository.find_by_reference("KB-6").await.unwrap().unwrap();
    assert!(done.is_terminal());
}

#[laravel::test]
async fn the_test_outcome_rework_generates_a_lineage_linked_tasks_ticket(app: Application) {
    chain_to_review(&app).await;
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // The failed-test findings on the Test ticket.
    let findings = todos_on("KB-5", Stage::Test, 1).await;
    TodoRepository
        .set_status(&findings[0], TodoStatus::RecordOnly)
        .await
        .unwrap();

    app.post("/api/tickets/KB-5/test-outcome")
        .json(json!({
            "outcome": "rework",
            "summary": "the failed-test gaps",
            "findings": [findings[0]],
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-6", "stage": "tasks", "status": "pending" } }));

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
            .any(|event| event.kind == "rework_ticket_created" && event.actor == "human-UI")
    );
}

#[laravel::test]
async fn execution_complete_refuses_while_todos_are_incomplete_then_auto_advances(app: Application) {
    chain_to_started_tasks(&app).await;
    let ids = todos_on("KB-3", Stage::Tasks, 2).await;

    // Incomplete execution: refused (422) AND a refusal event is logged
    // (pipeline-orchestration R4 — the engine enforces the precondition).
    app.post("/api/tickets/KB-3/execution-complete")
        .await
        .assert_status(422);
    let events = EventLogService::new().events_for("KB-3").await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "stage_action_refused" && event.actor == "human-UI")
    );

    // Complete the list: the auto-advance driver triggers Review with actor
    // `auto` (the whole transition carries the auto channel — R4).
    for id in &ids {
        app.patch(format!("/api/todos/{id}/status"))
            .json(json!({ "status": "complete" }))
            .await
            .assert_ok();
    }
    app.post("/api/tickets/KB-3/execution-complete")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-4", "stage": "review", "status": "pending" } }));

    let review_events = EventLogService::new().events_for("KB-4").await.unwrap();
    assert!(
        review_events
            .iter()
            .any(|event| event.kind == "ticket_created" && event.actor == "auto")
    );
}

#[laravel::test]
async fn done_tickets_refuse_the_outcome_endpoints(app: Application) {
    let done = done_ticket().await;
    // Done is terminal (ticket-lifecycle R5): no outcome is accepted.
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
    chain_to_review(&app).await;

    // Unknown outcome ⇒ 422.
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "maybe" }))
        .await
        .assert_status(422);

    // Rework without a summary ⇒ 422 (the summary seeds the rework artifact).
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "rework", "findings": ["todo-1"] }))
        .await
        .assert_status(422);

    // Rework without findings ⇒ 422 (rework tickets MUST carry new todos —
    // the engine enforces it). close-e2e-flow-divergences D1: the refusal is
    // ALSO audited — `stage_action_refused` on the source ticket, naming the
    // reason — and the state stands (no rework ticket born).
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "rework", "summary": "gaps" }))
        .await
        .assert_status(422);
    let events = EventLogService::new().events_for("KB-4").await.unwrap();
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
    let review = TicketRepository.find_by_reference("KB-4").await.unwrap().unwrap();
    assert_eq!(
        review.status,
        TicketStatus::Pending,
        "the refusal left the state unchanged"
    );
    assert!(
        TicketRepository.find_by_reference("KB-5").await.unwrap().is_none(),
        "no rework ticket was born"
    );

    // The TEST-outcome branch audits the same refusal — the single choke
    // point covers both branches (close-e2e-flow-divergences D1): advance to
    // the Test ticket, rework without findings ⇒ 422 + event on KB-5.
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();
    app.post("/api/tickets/KB-5/test-outcome")
        .json(json!({ "outcome": "rework", "summary": "gaps" }))
        .await
        .assert_status(422);
    let test_events = EventLogService::new().events_for("KB-5").await.unwrap();
    let test_refusals: Vec<_> = test_events
        .iter()
        .filter(|event| event.kind == "stage_action_refused")
        .collect();
    assert_eq!(test_refusals.len(), 1, "the test-branch refusal is audited too");
    assert!(
        test_refusals[0].detail.contains("requires at least one finding todo"),
        "the refusal names the reason: {}",
        test_refusals[0].detail
    );
    let test = TicketRepository.find_by_reference("KB-5").await.unwrap().unwrap();
    assert_eq!(
        test.status,
        TicketStatus::Pending,
        "the refusal left the state unchanged"
    );
    assert!(
        TicketRepository.find_by_reference("KB-6").await.unwrap().is_none(),
        "no rework ticket was born on the test branch either"
    );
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

    // Chain A — the UI path (no token ⇒ HumanUi) through a review outcome.
    chain_to_review(&app).await;
    app.post("/api/tickets/KB-4/review-outcome")
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok();

    // Chain B — the agent API path (scoped token ⇒ KanByte agent), identical
    // input on equivalent state (chain A minted KB-1..KB-5 — Brief, Spec,
    // Tasks, Review, and the Test ticket its outcome generated — so chain
    // B's Brief is KB-6 and its references shift by five).
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({ "title": "outcome work", "description": "d" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-6/green-light")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-6/create-spec")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-7/create-tasks")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-8/go").token(AGENT_TOKEN).await.assert_ok();
    let ids = todos_on("KB-8", Stage::Tasks, 2).await;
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
    app.post("/api/tickets/KB-8/execution-complete")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-9/review-outcome")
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
