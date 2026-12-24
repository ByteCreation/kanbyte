//! Phase E-1b gate — dependency gating at todo status transitions (task 5.1;
//! artifacts-and-todos R5): a BLOCKED todo (prerequisite unsatisfied) refuses
//! every status transition with 422 + the blocking dependency detail; it
//! proceeds once the prerequisite completes. Pause stays available while
//! blocked (halting work is never execution-relevant); resume refuses. No
//! dependency edges ⇒ no blocking (the pre-E-1b behavior — the existing todo
//! suite stays green).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::dependencies::DependencyResolver;
use app::domain::{DependencyTarget, Stage, TodoId, TodoStatus};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;

/// A ticket + an artifact + `count` todos on it; returns the ticket reference.
async fn ticket_with_todos(stage: Stage, count: usize) -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "gating work".to_string(),
            description: String::new(),
            stage,
            tags: vec![],
        })
        .await
        .unwrap();
    let artifact = ArtifactRepository.create(&ticket.reference, stage).await.unwrap();
    for _ in 0..count {
        TodoRepository.create(artifact.db_id).await.unwrap();
    }
    ticket.reference.to_string()
}

#[laravel::test]
async fn a_blocked_todo_refuses_every_status_transition_with_the_blocker_detail(app: Application) {
    ticket_with_todos(Stage::Tasks, 3).await;
    DependencyResolver::new()
        .link(&TodoId::new("todo-2"), DependencyTarget::Todo(TodoId::new("todo-1")))
        .await
        .unwrap();

    // todo-1 is future (unsatisfied): todo-2 is blocked — every transition
    // refuses with 422 naming the blocking prerequisite (R5).
    for status in ["in-progress", "complete", "paused"] {
        app.patch("/api/todos/todo-2/status")
            .json(json!({ "status": status }))
            .await
            .assert_status(422)
            .assert_see("todo-1")
            .assert_see("blocked");
    }

    // The prerequisite itself is unblocked (its own transitions proceed).
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_todo_unblocks_once_its_prerequisite_completes(app: Application) {
    ticket_with_todos(Stage::Tasks, 2).await;
    DependencyResolver::new()
        .link(&TodoId::new("todo-2"), DependencyTarget::Todo(TodoId::new("todo-1")))
        .await
        .unwrap();

    app.patch("/api/todos/todo-2/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_status(422);

    // The prerequisite completes...
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "complete" }))
        .await
        .assert_ok();

    // ...and the gated todo proceeds (fail-open on satisfaction — the
    // resolver's rule, resolved live at transition time).
    app.patch("/api/todos/todo-2/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn a_ticket_prerequisite_gates_until_the_ticket_closes(app: Application) {
    // todo/test→ticket edges (artifacts-and-todos R5): the todo on KB-2 waits
    // on ticket KB-1 closing.
    ticket_with_todos(Stage::Tasks, 1).await; // KB-1 + todo-1
    ticket_with_todos(Stage::Spec, 1).await; // KB-2 + todo-2

    DependencyResolver::new()
        .link(&TodoId::new("todo-2"), DependencyTarget::Ticket("KB-1".to_string()))
        .await
        .unwrap();

    app.patch("/api/todos/todo-2/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_status(422)
        .assert_see("KB-1");

    // KB-1 reaches Done (the pipeline's own transition)...
    TicketRepository
        .set_status("KB-1", app::domain::TicketStatus::Done)
        .await
        .unwrap();

    // ...and the todo unblocks.
    app.patch("/api/todos/todo-2/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn pause_stays_available_while_blocked_but_resume_refuses(app: Application) {
    ticket_with_todos(Stage::Tasks, 2).await;

    // todo-2 starts executing with no dependencies...
    app.patch("/api/todos/todo-2/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();

    // ...then becomes blocked mid-flight (the edge is linked after the start).
    DependencyResolver::new()
        .link(&TodoId::new("todo-2"), DependencyTarget::Todo(TodoId::new("todo-1")))
        .await
        .unwrap();

    // Pause is exempt: halting work is never execution-relevant.
    app.post("/api/todos/todo-2/pause").await.assert_ok();

    // Resume is gated: the prerequisite is still future.
    app.post("/api/todos/todo-2/resume")
        .await
        .assert_status(422)
        .assert_see("todo-1");

    // The prerequisite completes ⇒ the resume proceeds (back to in-progress).
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "complete" }))
        .await
        .assert_ok();
    app.post("/api/todos/todo-2/resume").await.assert_ok();

    let todo = TodoRepository.find_by_todo_id("todo-2").await.unwrap().unwrap();
    assert_eq!(todo.status, TodoStatus::InProgress);
}
