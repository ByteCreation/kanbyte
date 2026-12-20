//! Phase E-1a gate — todo endpoints (task 5.1; artifacts-and-todos R2/R3;
//! board-ui R6): list with ticket context, update-status, pause/resume,
//! send-message — plus the two guard families: record-only todos are
//! display-only (422 on every action) and actions on Done tickets refuse
//! (409 — Done is terminal).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketStatus, TodoStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-todo-agent-00000000000000000000000";

/// A ticket + an artifact + one todo on it; returns the ticket reference.
/// (Todos hang off artifacts, artifacts off tickets — the repository mints
/// the never-reused `todo-{n}` id.)
async fn ticket_with_todo(stage: Stage) -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "todo work".to_string(),
            description: String::new(),
            stage,
            tags: vec![],
        })
        .await
        .unwrap();
    let artifact = ArtifactRepository.create(ticket.reference(), stage).await.unwrap();
    TodoRepository.create(artifact.db_id).await.unwrap();
    ticket.reference().to_string()
}

/// A Done ticket with one todo on it.
async fn done_ticket_with_todo() -> String {
    let reference = ticket_with_todo(Stage::Tasks).await;
    TicketRepository
        .set_status(&reference, TicketStatus::Done)
        .await
        .unwrap();
    reference
}

#[laravel::test]
async fn the_todo_list_carries_its_ticket_context(app: Application) {
    ticket_with_todo(Stage::Tasks).await;

    app.get("/api/todos").await.assert_ok().assert_json(json!({
        "todos": [{
            "id": "todo-1",
            "status": "future",
            "ticket_reference": "KB-1",
        }]
    }));
}

#[laravel::test]
async fn a_status_update_is_logged_on_the_owning_ticket(app: Application) {
    ticket_with_todo(Stage::Tasks).await;

    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "complete" }))
        .await
        .assert_ok()
        .assert_json(json!({ "todo": { "id": "todo-1", "status": "complete" } }));

    // The transition is logged on the TICKET (artifacts-and-todos R3).
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "todo_status_changed");
    assert_eq!(events[0].actor, "human-UI");
    assert!(events[0].detail.contains("complete"));

    // An unknown status is refused (422).
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "not-a-status" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn pause_requires_in_progress_and_resume_requires_paused(app: Application) {
    ticket_with_todo(Stage::Tasks).await;

    // A future todo does not pause (board-ui R6: the popup lives on
    // in-progress rows).
    app.post("/api/todos/todo-1/pause").await.assert_status(422);

    TodoRepository
        .set_status("todo-1", TodoStatus::InProgress)
        .await
        .unwrap();

    // Pause: in-progress → paused + a Paused event.
    app.post("/api/todos/todo-1/pause")
        .await
        .assert_ok()
        .assert_json(json!({ "todo": { "status": "paused" } }));
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events[0].kind, "paused");

    // Resume: paused → in-progress (the status work resumes as) + a Resumed
    // event. A second resume is refused.
    app.post("/api/todos/todo-1/resume")
        .await
        .assert_ok()
        .assert_json(json!({ "todo": { "status": "in-progress" } }));
    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events[1].kind, "resumed");
    app.post("/api/todos/todo-1/resume").await.assert_status(422);
}

#[laravel::test]
async fn record_only_todos_refuse_every_action(app: Application) {
    ticket_with_todo(Stage::Tasks).await;

    // Setting a todo TO record-only is allowed (the review findings are
    // recorded that way).
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "record-only" }))
        .await
        .assert_ok();

    // ...but every action ON one is refused (artifacts-and-todos R3:
    // display-only, greyed out on the card).
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "complete" }))
        .await
        .assert_status(422);
    app.post("/api/todos/todo-1/pause").await.assert_status(422);
    app.post("/api/todos/todo-1/resume").await.assert_status(422);
    app.post("/api/todos/todo-1/message")
        .json(json!({ "message": "please action this" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn todos_on_done_tickets_are_refused(app: Application) {
    // A todo whose ticket is Done: Done is terminal (ticket-lifecycle R5),
    // so no todo action is accepted (the guard chain refuses with 409).
    done_ticket_with_todo().await;
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "complete" }))
        .await
        .assert_status(409);
    app.post("/api/todos/todo-1/message")
        .json(json!({ "message": "x" }))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn the_send_message_channel_logs_the_prompt(app: Application) {
    ticket_with_todo(Stage::Tasks).await;

    app.post("/api/todos/todo-1/message")
        .json(json!({ "message": "keep the migrations reversible" }))
        .await
        .assert_ok();

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "message_injected");
    assert_eq!(events[0].actor, "human-UI");
    assert_eq!(
        events[0].detail,
        "message for the executing agent of todo todo-1: keep the migrations reversible"
    );
}

#[laravel::test]
async fn the_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    AgentTokenRepository
        .create(
            "kb-agent",
            AGENT_TOKEN,
            vec!["todos:write".to_string(), "actor:kanbyte-agent".to_string()],
        )
        .await
        .unwrap();

    // The same action via both paths on equivalent state.
    ticket_with_todo(Stage::Tasks).await;
    ticket_with_todo(Stage::Tasks).await;

    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();
    app.patch("/api/todos/todo-2/status")
        .token(AGENT_TOKEN)
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();

    // Identical state...
    let ui_todo = TodoRepository.find_by_todo_id("todo-1").await.unwrap().unwrap();
    let agent_todo = TodoRepository.find_by_todo_id("todo-2").await.unwrap().unwrap();
    assert_eq!(ui_todo.status, agent_todo.status);

    // ...and identical event shape, only the actor differing.
    let ui_events = EventLogService::new().events_for("KB-1").await.unwrap();
    let agent_events = EventLogService::new().events_for("KB-2").await.unwrap();
    assert_eq!(ui_events.len(), 1);
    assert_eq!(agent_events.len(), 1);
    assert_eq!(ui_events[0].kind, agent_events[0].kind);
    assert_eq!(ui_events[0].actor, "human-UI");
    assert_eq!(agent_events[0].actor, "KanByte agent");
    assert_eq!(
        ui_events[0].detail.replace("todo-1", "<TODO>"),
        agent_events[0].detail.replace("todo-2", "<TODO>")
    );
}
