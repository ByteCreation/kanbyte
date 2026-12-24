//! Phase D gate — D4 dependency gating resolver (task 4.4) tests.
//!
//! todo→todo execution-order gating within one ticket and todo/test→ticket
//! edges (artifacts-and-todos R5): a todo is BLOCKED until its dependency
//! completes, resolution is the domain trait's fail-closed rule over a live
//! status snapshot, and malformed edges are rejected rather than stored.

use laravel::Application;

use app::application::dependencies::DependencyResolver;
use app::domain::{DependencyTarget, Ticket as TicketTrait, TodoId, TodoStatus};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::{TodoRepository, TodoView};

/// A fresh ticket with its artifact and `count` todos on it.
async fn ticket_with_todos(count: usize, stage: app::domain::Stage) -> (String, Vec<TodoView>) {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "gating fixture".to_string(),
            description: String::new(),
            stage,
            tags: vec![],
        })
        .await
        .unwrap();
    let artifact = ArtifactRepository.create(ticket.reference(), stage).await.unwrap();
    let mut todos = Vec::new();
    for _ in 0..count {
        todos.push(TodoRepository.create(artifact.db_id).await.unwrap());
    }
    (ticket.reference().to_string(), todos)
}

#[laravel::test]
async fn todo_to_todo_is_blocked_until_the_prerequisite_completes(_app: Application) {
    let resolver = DependencyResolver::new();
    let (_reference, todos) = ticket_with_todos(2, app::domain::Stage::Tasks).await;
    let (first, second) = (todos[0].id.clone(), todos[1].id.clone());

    resolver
        .link(&second, DependencyTarget::Todo(first.clone()))
        .await
        .unwrap();

    // Future prerequisite → blocked; in-progress is still blocked.
    assert!(resolver.is_blocked(&second).await.unwrap());
    TodoRepository
        .set_status(first.as_str(), TodoStatus::InProgress)
        .await
        .unwrap();
    assert!(resolver.is_blocked(&second).await.unwrap());

    // Complete prerequisite → released.
    TodoRepository
        .set_status(first.as_str(), TodoStatus::Complete)
        .await
        .unwrap();
    assert!(!resolver.is_blocked(&second).await.unwrap());
}

#[laravel::test]
async fn todo_to_ticket_is_blocked_until_the_ticket_completes(_app: Application) {
    let resolver = DependencyResolver::new();
    let (_reference, todos) = ticket_with_todos(1, app::domain::Stage::Tasks).await;
    let blocker = ticket_with_todos(0, app::domain::Stage::Review).await.0;
    let todo = todos[0].id.clone();

    resolver
        .link(&todo, DependencyTarget::Ticket(blocker.clone()))
        .await
        .unwrap();
    assert!(resolver.is_blocked(&todo).await.unwrap(), "pending ticket blocks");

    // Single-ticket lifecycle: Done is the only terminal status — a ticket
    // is never closed by a successor, it advances stage in place. InProgress
    // does not release; Done does.
    TicketRepository
        .set_status(&blocker, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    assert!(
        resolver.is_blocked(&todo).await.unwrap(),
        "in-progress ticket still blocks"
    );

    TicketRepository
        .set_status(&blocker, app::domain::TicketStatus::Done)
        .await
        .unwrap();
    assert!(!resolver.is_blocked(&todo).await.unwrap(), "done ticket releases");
}

#[laravel::test]
async fn gating_is_fail_closed_on_unknown_ticket_statuses(_app: Application) {
    let resolver = DependencyResolver::new();
    let (_reference, todos) = ticket_with_todos(1, app::domain::Stage::Tasks).await;
    let todo = todos[0].id.clone();

    // The referenced ticket does not exist: its status is unknown, and the
    // domain resolver must treat unknown as unsatisfied — never release.
    resolver
        .link(&todo, DependencyTarget::Ticket("KB-does-not-exist".to_string()))
        .await
        .unwrap();
    assert!(resolver.is_blocked(&todo).await.unwrap());
}

#[laravel::test]
async fn cross_ticket_todo_edges_are_rejected(_app: Application) {
    let resolver = DependencyResolver::new();
    let (_reference, todos) = ticket_with_todos(1, app::domain::Stage::Tasks).await;
    let (_other_reference, other_todos) = ticket_with_todos(1, app::domain::Stage::Spec).await;

    let error = resolver
        .link(&todos[0].id, DependencyTarget::Todo(other_todos[0].id.clone()))
        .await
        .expect_err("todo-to-todo edges must stay within one ticket");
    assert!(format!("{error:?}").contains("within one ticket"), "{error:?}");

    // Same-ticket edges are accepted and gate on the prerequisite's status.
    let (_same_reference, same_todos) = ticket_with_todos(2, app::domain::Stage::Tasks).await;
    resolver
        .link(&same_todos[1].id, DependencyTarget::Todo(same_todos[0].id.clone()))
        .await
        .unwrap();
    assert!(resolver.is_blocked(&same_todos[1].id).await.unwrap());
    TodoRepository
        .set_status(same_todos[0].id.as_str(), TodoStatus::Complete)
        .await
        .unwrap();
    assert!(!resolver.is_blocked(&same_todos[1].id).await.unwrap());
}

#[laravel::test]
async fn link_is_idempotent_and_prerequisites_dependents_round_trip(_app: Application) {
    let resolver = DependencyResolver::new();
    let (_reference, todos) = ticket_with_todos(3, app::domain::Stage::Tasks).await;
    let (first, second, third) = (todos[0].id.clone(), todos[1].id.clone(), todos[2].id.clone());

    resolver
        .link(&second, DependencyTarget::Todo(first.clone()))
        .await
        .unwrap();
    resolver
        .link(&second, DependencyTarget::Todo(first.clone()))
        .await
        .unwrap();
    resolver
        .link(&third, DependencyTarget::Todo(first.clone()))
        .await
        .unwrap();

    assert_eq!(
        resolver.prerequisites(&second).await.unwrap(),
        [DependencyTarget::Todo(first.clone())],
        "re-linking an existing edge is a no-op"
    );
    assert_eq!(
        resolver.dependents(&first).await.unwrap(),
        [second.clone(), third.clone()]
    );
    assert!(
        resolver
            .dependents(&TodoId::new("todo-unknown"))
            .await
            .unwrap()
            .is_empty()
    );
}
