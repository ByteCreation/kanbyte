//! add-todo-creation gate — the two todo write endpoints: create on a
//! ticket (`POST /api/tickets/{reference}/todos` — artifact ensured,
//! `TodoCreated` logged) and the description edit (`PATCH /api/todos/{todo_id}`
//! — `TodoDescriptionUpdated` logged; unknown todo ⇒ 422). Creation is
//! AGENT-DRIVEN (the UI has no "add todo" control — agents populate todos,
//! matching the flow); the dual-path parity leg is the last test here
//! (design D4 — the contract harness pilots are untouched, additive).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::artifacts::ArtifactService;
use app::application::event_log::EventLogService;
use app::domain::{Actor, Stage, Ticket as TicketTrait, TicketStatus, TodoStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-todo-creation-00000000000000";

/// A plain ticket with NO artifact yet — creation must ensure it.
async fn bare_ticket(stage: Stage) -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "todo creation work".to_string(),
            description: String::new(),
            stage,
            tags: vec![],
        })
        .await
        .unwrap();
    ticket.reference().to_string()
}

#[laravel::test]
async fn creating_a_todo_ensures_the_artifact_and_logs_todo_created(app: Application) {
    let reference = bare_ticket(Stage::Tasks).await;

    app.post(format!("/api/tickets/{reference}/todos"))
        .json(json!({ "description": "Implement the ingest endpoint" }))
        .await
        .assert_created()
        .assert_json(json!({
            "todo": {
                "id": "todo-1",
                "status": "future",
                "description": "Implement the ingest endpoint",
                "ticket_reference": "KB-1",
            }
        }));

    // The artifact was ensured (find-or-create) and the todo attaches to it
    // — no orphan, no failure (spec: "Creation ensures the artifact").
    let artifact = ArtifactRepository
        .find_by_ticket_and_stage("KB-1", Stage::Tasks)
        .await
        .unwrap()
        .expect("the ticket's artifact was ensured");
    let todos = TodoRepository.all().await.unwrap();
    assert_eq!(todos.len(), 1);
    assert_eq!(todos[0].artifact_id, artifact.db_id);
    assert_eq!(todos[0].description.as_deref(), Some("Implement the ingest endpoint"));

    // The creation is logged on the OWNING ticket (artifacts-and-todos R2).
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "todo_created");
    assert_eq!(events[0].actor, "human-UI");
    assert!(events[0].detail.contains("todo-1"));

    // The card's list resource surfaces the description.
    app.get("/api/todos").await.assert_ok().assert_json(json!({
        "todos": [{ "id": "todo-1", "description": "Implement the ingest endpoint" }]
    }));
}

#[laravel::test]
async fn description_and_status_are_optional_at_creation(app: Application) {
    let reference = bare_ticket(Stage::Tasks).await;

    // No body fields at all: null description, default status `future`.
    app.post(format!("/api/tickets/{reference}/todos"))
        .json(json!({}))
        .await
        .assert_created()
        .assert_json(json!({
            "todo": { "id": "todo-1", "status": "future", "description": null }
        }));

    // The caller's initial status and assigned agent are honoured (creation
    // takes `future` / `in-progress` only — D3).
    app.post(format!("/api/tickets/{reference}/todos"))
        .json(json!({ "status": "in-progress", "assigned_agent": "TASK-EXECUTOR ada" }))
        .await
        .assert_created()
        .assert_json(json!({
            "todo": {
                "id": "todo-2",
                "status": "in-progress",
                "assigned_agent": "TASK-EXECUTOR ada",
            }
        }));

    // Every call mints a NEW todo (never-reused ids; creation is not
    // idempotent — a retry duplicates by design).
    let todos = TodoRepository.all().await.unwrap();
    assert_eq!(todos.len(), 2);
    assert_ne!(todos[0].id, todos[1].id);
}

#[laravel::test]
async fn creation_guards_refuse_unknown_done_and_inactive_tickets(app: Application) {
    // Unknown ticket ⇒ 404.
    app.post("/api/tickets/KB-9/todos")
        .json(json!({ "description": "x" }))
        .await
        .assert_status(404);

    // Done is terminal ⇒ 409 (ticket-lifecycle R5); inactive (soft-deleted)
    // ⇒ 422 (restore first) — the ticket-state guard family.
    let done = bare_ticket(Stage::Tasks).await;
    TicketRepository.set_status(&done, TicketStatus::Done).await.unwrap();
    app.post(format!("/api/tickets/{done}/todos"))
        .json(json!({}))
        .await
        .assert_status(409);

    let inactive = bare_ticket(Stage::Tasks).await;
    TicketRepository.soft_delete(&inactive, Actor::HumanUi).await.unwrap();
    app.post(format!("/api/tickets/{inactive}/todos"))
        .json(json!({}))
        .await
        .assert_status(422);

    // The lifecycle's other statuses are transitions, not creation states
    // (D3) ⇒ 422; unknown statuses refuse too.
    let reference = bare_ticket(Stage::Tasks).await;
    for status in ["complete", "paused", "record-only", "not-a-status"] {
        app.post(format!("/api/tickets/{reference}/todos"))
            .json(json!({ "status": status }))
            .await
            .assert_status(422);
    }
}

#[laravel::test]
async fn a_description_edit_logs_the_event_and_touches_no_artifact_version(app: Application) {
    let reference = bare_ticket(Stage::Tasks).await;
    app.post(format!("/api/tickets/{reference}/todos"))
        .json(json!({ "description": "Implement the ingest endpoint" }))
        .await
        .assert_created();
    // An artifact version exists before the edit (the seed).
    ArtifactService::new()
        .append_version(&reference, Stage::Tasks, "the task list", Actor::KanByteAgent)
        .await
        .unwrap();

    // THE DESCRIPTION EDIT — the blocker path.
    app.patch("/api/todos/todo-1")
        .json(json!({ "description": "BLOCKED: the upstream schema is missing" }))
        .await
        .assert_ok()
        .assert_json(json!({ "todo": { "id": "todo-1" } }));

    // The description is updated...
    let todo = TodoRepository.find_by_todo_id("todo-1").await.unwrap().unwrap();
    assert_eq!(
        todo.description.as_deref(),
        Some("BLOCKED: the upstream schema is missing")
    );

    // ...logged as a DISTINCT event on the owning ticket (History separates
    // the edit from a status move)...
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    let updates: Vec<_> = events
        .iter()
        .filter(|event| event.kind == "todo_description_updated")
        .collect();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].actor, "human-UI");
    assert!(updates[0].detail.contains("BLOCKED: the upstream schema is missing"));

    // ...and the artifact versions are UNCHANGED (D1: a blocker note must
    // not fork the artifact version).
    let versions = ArtifactService::new().versions(&reference, Stage::Tasks).await.unwrap();
    assert_eq!(versions.len(), 1);

    // An empty description refuses (the edit must carry text).
    app.patch("/api/todos/todo-1")
        .json(json!({ "description": "" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn record_only_todos_accept_description_edits(app: Application) {
    // The Review/Test stages record findings and blockers ON todo items —
    // findings are record-only todos, so the description edit is the one
    // write a record-only todo accepts (the action family refuses it).
    let reference = bare_ticket(Stage::Tasks).await;
    app.post(format!("/api/tickets/{reference}/todos"))
        .json(json!({}))
        .await
        .assert_created();
    TodoRepository
        .set_status("todo-1", TodoStatus::RecordOnly)
        .await
        .unwrap();

    app.patch("/api/todos/todo-1")
        .json(json!({ "description": "finding: the spec omits rate limiting" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn an_unknown_todo_description_update_refuses_with_422(app: Application) {
    let before = EventLogService::new().all_events().await.unwrap().len();

    // The spec delta's refusal for this path: 422 (not the 404 the action
    // endpoints carry), and NO event is logged.
    app.patch("/api/todos/todo-999")
        .json(json!({ "description": "x" }))
        .await
        .assert_status(422);

    let after = EventLogService::new().all_events().await.unwrap().len();
    assert_eq!(before, after);
}

#[laravel::test]
async fn the_ui_and_agent_paths_differ_only_in_actor_on_todo_creation(app: Application) {
    AgentTokenRepository
        .create(
            "kb-agent",
            AGENT_TOKEN,
            vec!["todos:write".to_string(), "actor:kanbyte-agent".to_string()],
        )
        .await
        .unwrap();

    // Equivalent state: one bare ticket per path.
    let ui = bare_ticket(Stage::Tasks).await; // KB-1
    let agent = bare_ticket(Stage::Tasks).await; // KB-2

    // CREATE via both channels — identical input.
    app.post(format!("/api/tickets/{ui}/todos"))
        .json(json!({ "description": "Implement the ingest endpoint" }))
        .await
        .assert_created();
    app.post(format!("/api/tickets/{agent}/todos"))
        .token(AGENT_TOKEN)
        .json(json!({ "description": "Implement the ingest endpoint" }))
        .await
        .assert_created();

    // Identical state (modulo the minted todo ids)...
    let ui_todo = TodoRepository.find_by_todo_id("todo-1").await.unwrap().unwrap();
    let agent_todo = TodoRepository.find_by_todo_id("todo-2").await.unwrap().unwrap();
    assert_eq!(ui_todo.status, agent_todo.status);
    assert_eq!(ui_todo.description, agent_todo.description);
    assert_eq!(ui_todo.assigned_agent, agent_todo.assigned_agent);

    // ...and identical event shape, only the actor differing (api-parity R2).
    let ui_events = EventLogService::new().events_for(&ui).await.unwrap();
    let agent_events = EventLogService::new().events_for(&agent).await.unwrap();
    assert_eq!(ui_events.len(), 1);
    assert_eq!(agent_events.len(), 1);
    assert_eq!(ui_events[0].kind, agent_events[0].kind);
    assert_eq!(ui_events[0].actor, "human-UI");
    assert_eq!(agent_events[0].actor, "KanByte agent");
    assert_eq!(
        ui_events[0].detail.replace("todo-1", "<TODO>"),
        agent_events[0].detail.replace("todo-2", "<TODO>")
    );

    // The description EDIT via both channels too.
    app.patch("/api/todos/todo-1")
        .json(json!({ "description": "BLOCKED: waiting on the schema" }))
        .await
        .assert_ok();
    app.patch("/api/todos/todo-2")
        .token(AGENT_TOKEN)
        .json(json!({ "description": "BLOCKED: waiting on the schema" }))
        .await
        .assert_ok();

    let ui_events = EventLogService::new().events_for(&ui).await.unwrap();
    let agent_events = EventLogService::new().events_for(&agent).await.unwrap();
    assert_eq!(ui_events.len(), 2);
    assert_eq!(ui_events[1].kind, "todo_description_updated");
    assert_eq!(agent_events[1].kind, "todo_description_updated");
    assert_eq!(ui_events[1].actor, "human-UI");
    assert_eq!(agent_events[1].actor, "KanByte agent");
    assert_eq!(
        ui_events[1].detail.replace("todo-1", "<TODO>"),
        agent_events[1].detail.replace("todo-2", "<TODO>")
    );
}
