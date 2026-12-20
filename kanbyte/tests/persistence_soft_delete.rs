//! Phase C gate C3 — soft-delete / restore round-trip tests.
//!
//! ticket-lifecycle R4: deletion is status-only (`Inactive`), a ticket is
//! never hard-deleted, and both transitions are recorded as events under the
//! real `EventKind` variants `TicketSoftDeleted` / `TicketRestored` (FLAG A,
//! resolved in phase D).

use laravel::Application;

use app::domain::{self, Actor, EventKind, Ticket as TicketTrait};
use app::infra::sqlite::events::EventRepository;
use app::infra::sqlite::mapping::{TICKET_RESTORED, TICKET_SOFT_DELETED};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::models::Ticket as TicketModel;

#[laravel::test]
async fn soft_delete_sets_inactive_and_records_an_event(_app: Application) {
    let tickets = TicketRepository;
    let events = EventRepository;
    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: "refactor the auth layer".to_string(),
            stage: domain::Stage::Spec,
            tags: vec!["api".to_string(), "ui".to_string()],
        })
        .await
        .unwrap();
    tickets
        .set_status(ticket.reference(), domain::TicketStatus::InProgress)
        .await
        .unwrap();

    let deleted = tickets.soft_delete(ticket.reference(), Actor::HumanUi).await.unwrap();

    // Status-only deletion: inactive, but every other field survives.
    assert!(deleted.is_inactive());
    assert!(!deleted.is_active());
    assert_eq!(deleted.status(), domain::TicketStatus::Inactive);
    let reloaded = tickets.find_by_reference(ticket.reference()).await.unwrap().unwrap();
    assert_eq!(reloaded.db_id(), ticket.db_id());
    assert_eq!(reloaded.reference(), ticket.reference());
    assert_eq!(reloaded.stage(), ticket.stage());
    assert_eq!(reloaded.tags(), ticket.tags());
    assert_eq!(reloaded.title, ticket.title);

    // The transition is recorded as an event in the same transaction.
    let recorded = events.events_for(ticket.reference()).await.unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].kind, TICKET_SOFT_DELETED);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::TicketSoftDeleted));
    assert_eq!(recorded[0].actor_channel(), Some(Actor::HumanUi));
    assert_eq!(recorded[0].ticket_reference, ticket.reference());
}

#[laravel::test]
async fn restore_returns_an_inactive_ticket_to_active_and_records_an_event(_app: Application) {
    let tickets = TicketRepository;
    let events = EventRepository;
    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: domain::Stage::Brief,
            tags: vec![],
        })
        .await
        .unwrap();

    tickets
        .soft_delete(ticket.reference(), Actor::OverseerAgent)
        .await
        .unwrap();
    let restored = tickets.restore(ticket.reference(), Actor::HumanUi).await.unwrap();

    // Restore re-enters the lifecycle at Pending (the domain default).
    assert!(restored.is_active());
    assert_eq!(restored.status(), domain::TicketStatus::Pending);

    // Both transitions are in the log, in append order.
    let recorded = events.events_for(ticket.reference()).await.unwrap();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0].kind, TICKET_SOFT_DELETED);
    assert_eq!(recorded[1].kind, TICKET_RESTORED);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::TicketSoftDeleted));
    assert_eq!(recorded[1].event_kind(), Some(EventKind::TicketRestored));
    assert!(recorded[1].seq > recorded[0].seq);
    assert_eq!(recorded[0].actor_channel(), Some(Actor::OverseerAgent));
    assert_eq!(recorded[1].actor_channel(), Some(Actor::HumanUi));
}

#[laravel::test]
async fn soft_deleted_rows_are_never_removed(_app: Application) {
    let tickets = TicketRepository;
    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: domain::Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap();

    let rows_before = TicketModel::query().count().await.unwrap();
    tickets.soft_delete(ticket.reference(), Actor::Auto).await.unwrap();
    let rows_after = TicketModel::query().count().await.unwrap();
    assert_eq!(rows_before, rows_after, "soft delete must not remove the row");

    // The deleted ticket stays fully queryable (ticket-lifecycle R4/R5).
    let found = tickets.find_by_reference(ticket.reference()).await.unwrap();
    assert!(found.is_some());
    assert!(found.unwrap().is_inactive());
}
