//! Phase C gate C2 — persistence constraint tests.
//!
//! Every uniqueness/never-reuse promise from design decision 6 is enforced by
//! a DB constraint and proven here by attempting the violation: collision
//! attempts fail, re-use attempts fail, and the minted ids surface stably.

use laravel::Application;
use laravel::model::create;

use app::domain::{self, Ticket as TicketTrait, Todo as TodoTrait};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;
use app::models::{Ticket as TicketModel, TicketStage, Todo as TodoModel};

fn new_ticket(stage: domain::Stage) -> NewTicket {
    NewTicket {
        title: "auth refactor".to_string(),
        description: "refactor the auth layer".to_string(),
        stage,
        tags: vec!["auth".to_string()],
    }
}

#[laravel::test]
async fn duplicate_ticket_references_fail(_app: Application) {
    let tickets = TicketRepository;
    let first = tickets.create(new_ticket(domain::Stage::Brief)).await.unwrap();
    assert_eq!(first.reference(), "KB-1");

    // A second ticket minted through the repository gets a fresh reference.
    let second = tickets.create(new_ticket(domain::Stage::Spec)).await.unwrap();
    assert_eq!(second.reference(), "KB-2");

    // A direct insert re-using the first reference violates the unique index.
    let collision = create!(TicketModel {
        reference: first.reference().to_string(),
        title: "collision".to_string(),
        description: String::new(),
        stage: TicketStage::Tasks,
        tags: vec![],
    })
    .await;
    assert!(collision.is_err(), "duplicate reference must fail at the DB");
}

#[laravel::test]
async fn ticket_references_persist_across_stage_advancements(_app: Application) {
    let tickets = TicketRepository;
    let ticket = tickets.create(new_ticket(domain::Stage::Brief)).await.unwrap();

    // The reference survives the round trip as the ONE ticket walks stages in
    // place (single-ticket lifecycle): stage advancement never re-mints it,
    // and the reference stays the lookup key throughout.
    tickets
        .set_stage(ticket.reference(), domain::Stage::Spec)
        .await
        .unwrap();
    let reloaded = tickets.find_by_reference(ticket.reference()).await.unwrap().unwrap();
    assert_eq!(reloaded.reference(), ticket.reference());
    assert_eq!(reloaded.stage, domain::Stage::Spec);

    tickets
        .set_stage(ticket.reference(), domain::Stage::Done)
        .await
        .unwrap();
    let reloaded = tickets.find_by_reference(ticket.reference()).await.unwrap().unwrap();
    assert_eq!(reloaded.reference(), ticket.reference());
    assert_eq!(reloaded.stage, domain::Stage::Done);
    assert_eq!(tickets.all().await.unwrap().len(), 1, "no successor is minted");
}

#[laravel::test]
async fn duplicate_todo_ids_fail(_app: Application) {
    let artifacts = ArtifactRepository;
    let todos = TodoRepository;
    let artifact = artifacts.create("KB-1", domain::Stage::Tasks).await.unwrap();

    let first = todos.create(artifact.db_id).await.unwrap();
    assert_eq!(first.id().as_str(), "todo-1");

    // A direct insert re-using the minted id violates the unique index.
    let collision = create!(TodoModel {
        todo_id: first.id().as_str().to_string(),
        artifact_id: artifact.db_id,
    })
    .await;
    assert!(collision.is_err(), "duplicate todo id must fail at the DB");
}

#[laravel::test]
async fn todo_ids_are_never_reused(_app: Application) {
    let artifacts = ArtifactRepository;
    let todos = TodoRepository;
    let artifact = artifacts.create("KB-1", domain::Stage::Tasks).await.unwrap();

    let first = todos.create(artifact.db_id).await.unwrap();
    let second = todos.create(artifact.db_id).await.unwrap();
    assert_ne!(first.id(), second.id());
    assert_eq!(second.id().as_str(), "todo-2");

    // Even a "retired" id cannot be re-issued: the row persists and the
    // unique index blocks the re-use.
    let reuse = create!(TodoModel {
        todo_id: first.id().as_str().to_string(),
        artifact_id: artifact.db_id,
    })
    .await;
    assert!(reuse.is_err(), "a retired todo id must never be re-issued");

    // The next minted id keeps advancing past the retired one.
    let third = todos.create(artifact.db_id).await.unwrap();
    assert_eq!(third.id().as_str(), "todo-3");
}

#[laravel::test]
async fn ticket_db_id_is_surfaced_and_stable(_app: Application) {
    let tickets = TicketRepository;
    let created = tickets.create(new_ticket(domain::Stage::Brief)).await.unwrap();
    assert_eq!(created.db_id(), 1);

    let reloaded = tickets.find(created.db_id()).await.unwrap().unwrap();
    assert_eq!(reloaded.db_id(), created.db_id());
    assert_eq!(reloaded.reference(), created.reference());

    // Status transitions never move the id or the reference (Done cards show
    // the db_id for direct lookup; ticket-lifecycle R6).
    let updated = tickets
        .set_status(created.reference(), domain::TicketStatus::GreenLit)
        .await
        .unwrap();
    assert_eq!(updated.db_id(), created.db_id());
    assert_eq!(updated.reference(), created.reference());
    assert_eq!(updated.status(), domain::TicketStatus::GreenLit);
}
