//! Phase C gate C2 — persistence constraint tests.
//!
//! Every uniqueness/never-reuse promise from design decision 6 is enforced by
//! a DB constraint and proven here by attempting the violation: collision
//! attempts fail, re-use attempts fail, and the minted ids surface stably.

use laravel::Application;
use laravel::model::create;

use app::domain::{self, EdgeKind, Ticket as TicketTrait, TicketChain as TicketChainTrait, Todo as TodoTrait};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::chain::ChainRepository;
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
async fn ticket_references_persist_across_chain_edges(_app: Application) {
    let tickets = TicketRepository;
    let chains = ChainRepository;
    let root = tickets.create(new_ticket(domain::Stage::Brief)).await.unwrap();
    let successor = tickets.create(new_ticket(domain::Stage::Tasks)).await.unwrap();

    chains
        .link(EdgeKind::Generated, root.reference(), successor.reference())
        .await
        .unwrap();
    chains
        .link(EdgeKind::ClosedBy, successor.reference(), root.reference())
        .await
        .unwrap();
    chains
        .link(EdgeKind::Origin, successor.reference(), root.reference())
        .await
        .unwrap();

    // The references survive the round trip: the graph resolves through them.
    let graph = chains.graph().await.unwrap();
    assert_eq!(graph.origin(successor.reference()), Some(root.reference().to_string()));
    assert_eq!(graph.generated(root.reference()), [successor.reference()]);
    assert_eq!(
        graph.closed_by(root.reference()),
        Some(successor.reference().to_string())
    );

    // Re-linking an existing triple is idempotent — no duplicate rows.
    chains
        .link(EdgeKind::Generated, root.reference(), successor.reference())
        .await
        .unwrap();
    let graph = chains.graph().await.unwrap();
    assert_eq!(graph.edges().len(), 3);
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
