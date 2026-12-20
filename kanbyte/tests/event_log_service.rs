//! Phase D gate — D1 event hub (task 4.1) tests.
//!
//! The hub is the single emission path: every state mutation records exactly
//! one event with its actor channel, every history-and-event-log R1 kind is
//! emittable individually (pause ≠ resume; spawn / archive / rename distinct),
//! and ticketless system-scoped events stay out of ticket timelines.

use laravel::Application;

use app::application::event_log::{EventLogService, NO_TICKET_REFERENCE};
use app::domain::{Actor, EventKind, Stage, Ticket as TicketTrait};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

#[laravel::test]
async fn a_mutation_emits_exactly_one_event_through_the_hub(_app: Application) {
    let events = EventLogService::new();
    let tickets = TicketRepository;

    // Ticket-creation mutation: create + one hub record → exactly one event.
    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Brief,
            tags: vec![],
        })
        .await
        .unwrap();
    events
        .record(ticket.reference(), EventKind::TicketCreated, Actor::HumanUi, "brief")
        .await
        .unwrap();

    let recorded = events.events_for(ticket.reference()).await.unwrap();
    assert_eq!(recorded.len(), 1, "one mutation must emit exactly one event");
    assert_eq!(recorded[0].event_kind(), Some(EventKind::TicketCreated));
    assert_eq!(recorded[0].actor_channel(), Some(Actor::HumanUi));
    assert_eq!(recorded[0].detail, "brief");

    // A second mutation appends exactly one more event, in append order.
    events
        .record(ticket.reference(), EventKind::HumanGreenLight, Actor::HumanUi, "")
        .await
        .unwrap();
    let recorded = events.events_for(ticket.reference()).await.unwrap();
    assert_eq!(recorded.len(), 2);
    assert!(recorded[1].seq > recorded[0].seq);
    assert_eq!(recorded[1].event_kind(), Some(EventKind::HumanGreenLight));
}

/// Every R1 kind individually (reviewer N5: the "14 categories" phrasing is a
/// documentation grouping — pause/resume and spawn/archive/rename are distinct
/// event types), plus the ticket-lifecycle R4 soft-delete/restore kinds.
fn every_kind_individually() -> Vec<EventKind> {
    let mut kinds = vec![
        EventKind::TicketCreated,
        EventKind::HumanGreenLight,
        EventKind::ArtifactVersionAppended,
        EventKind::StagePromptVersionAppended,
        EventKind::TodoStatusChanged,
        EventKind::Paused,
        EventKind::Resumed,
        EventKind::MessageInjected,
        EventKind::SubAgentSpawned,
        EventKind::SubAgentArchived,
        EventKind::SubAgentRenamed,
        EventKind::ReviewerSignoffIteration,
        EventKind::TicketClosed,
        EventKind::TicketSoftDeleted,
        EventKind::TicketRestored,
        EventKind::ReworkTicketCreated,
        EventKind::StallDetected,
        EventKind::StallRecoveryAttempted,
        EventKind::ThinkingFallbackRecorded,
        // FLAG D2 (beyond R1, like the soft-delete/restore kinds): the
        // pipeline-orchestration R2 green-light gate refusal event.
        EventKind::StageActionRefused,
    ];
    for stage in [
        Stage::Brief,
        Stage::Spec,
        Stage::Tasks,
        Stage::Review,
        Stage::Test,
        Stage::Done,
    ] {
        kinds.push(EventKind::StageTriggered(stage));
    }
    kinds
}

#[laravel::test]
async fn every_r1_kind_is_emittable_individually_with_its_actor(_app: Application) {
    let events = EventLogService::new();
    let kinds = every_kind_individually();

    for (index, kind) in kinds.iter().enumerate() {
        let actor = if index % 2 == 0 {
            Actor::OverseerAgent
        } else {
            Actor::Auto
        };
        events.record("KB-1", *kind, actor, "").await.unwrap();
    }

    let recorded = events.events_for("KB-1").await.unwrap();
    assert_eq!(recorded.len(), kinds.len());
    assert_eq!(events.count().await.unwrap(), kinds.len() as u64);
    for (kind, stored) in kinds.iter().zip(&recorded) {
        assert_eq!(stored.event_kind(), Some(*kind));
        assert!(stored.actor_channel().is_some());
    }

    // The distinct pairs stay distinct in the timeline (N5).
    assert_ne!(EventKind::Paused, EventKind::Resumed);
    let pause_then_resume = events
        .all_events()
        .await
        .unwrap()
        .into_iter()
        .filter(|stored| matches!(stored.event_kind(), Some(EventKind::Paused) | Some(EventKind::Resumed)))
        .count();
    assert_eq!(pause_then_resume, 2);
}

#[laravel::test]
async fn ticketless_events_stay_out_of_ticket_history(_app: Application) {
    let events = EventLogService::new();

    events
        .record(
            NO_TICKET_REFERENCE,
            EventKind::StagePromptVersionAppended,
            Actor::Auto,
            "spec prompt v1 appended",
        )
        .await
        .unwrap();

    assert_eq!(events.count().await.unwrap(), 1);
    assert!(
        events.events_for("KB-1").await.unwrap().is_empty(),
        "a ticketless event must never appear in a ticket timeline"
    );
    let all = events.all_events().await.unwrap();
    assert_eq!(all[0].ticket_reference, NO_TICKET_REFERENCE);
    assert_eq!(all[0].event_kind(), Some(EventKind::StagePromptVersionAppended));
}
