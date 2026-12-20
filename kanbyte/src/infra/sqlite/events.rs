//! Event log persistence: append-only rows in the `events` table.
//!
//! Events are recorded through the domain-agnostic [`Event`] model and
//! surfaced as [`StoredEvent`]. The domain `EventLog` trait is sync while this
//! repository is async, so the trait has no DB-backed impl; the application
//! [`EventLog`](crate::application::event_log::EventLogService) service wraps
//! this repository and is the single emission path (design decision 13; the
//! domain `Event::record` constructor exists for any future DB-backed trait
//! impl — see FLAG B in `src/domain/event_log.rs`).

use laravel::db;
use laravel::model::create;
use laravel::time::Timestamp;

use crate::domain::{Actor, EventKind};
use crate::infra::sqlite::mapping;
use crate::models::Event;

/// A persisted event row, surfaced with DB-native types plus parse helpers for
/// the domain enums. Mirrors the domain `Event` accessors.
#[derive(Clone, Debug)]
pub struct StoredEvent {
    pub db_id: i64,
    pub seq: i64,
    pub occurred_at: Timestamp,
    pub ticket_reference: String,
    /// Raw stored kind string; [`StoredEvent::event_kind`] parses the domain
    /// variant when one exists (every recorded kind does since FLAG A).
    pub kind: String,
    pub stage: Option<String>,
    /// Raw stored actor channel string.
    pub actor: String,
    pub detail: String,
}

impl StoredEvent {
    pub fn event_kind(&self) -> Option<EventKind> {
        mapping::event_kind_from_stored(&self.kind, self.stage.as_deref())
    }

    pub fn actor_channel(&self) -> Option<Actor> {
        match self.actor.as_str() {
            "human-UI" => Some(Actor::HumanUi),
            "Overseer-Agent" => Some(Actor::OverseerAgent),
            "KanByte agent" => Some(Actor::KanByteAgent),
            "auto" => Some(Actor::Auto),
            _ => None,
        }
    }
}

fn from_model(row: &Event) -> StoredEvent {
    StoredEvent {
        db_id: row.id,
        seq: row.seq,
        occurred_at: row.occurred_at,
        ticket_reference: row.ticket_reference.clone(),
        kind: row.kind.clone(),
        stage: row.stage.clone(),
        actor: row.actor.clone(),
        detail: row.detail.clone(),
    }
}

/// Append one event row, assigning the next global `seq` and the current time.
/// This is the only write path; there is no update or delete (append-only,
/// history-and-event-log R1).
async fn append(
    ticket_reference: &str,
    kind: &str,
    stage: Option<&str>,
    actor: &str,
    detail: &str,
) -> laravel::Result<StoredEvent> {
    db::transaction(async |_| {
        let seq = Event::query().max(Event::seq).await?.unwrap_or(0) + 1;
        let row = create!(Event {
            seq,
            ticket_reference: ticket_reference.to_string(),
            kind: kind.to_string(),
            stage: stage.map(str::to_string),
            actor: actor.to_string(),
            detail: detail.to_string(),
            occurred_at: laravel::now(),
        })
        .await?;
        Ok(from_model(&row))
    })
    .await
}

/// Repository for the append-only event log.
#[derive(Clone, Copy, Debug, Default)]
pub struct EventRepository;

impl EventRepository {
    /// Record a domain `EventKind` for a ticket.
    pub async fn record(
        &self,
        ticket_reference: &str,
        kind: EventKind,
        actor: Actor,
        detail: impl Into<String>,
    ) -> laravel::Result<StoredEvent> {
        let (stored_kind, stored_stage) = mapping::event_kind_to_stored(&kind);
        append(
            ticket_reference,
            &stored_kind,
            stored_stage.as_deref(),
            actor.as_str(),
            &detail.into(),
        )
        .await
    }

    /// One ticket's events in append order — the History dropdown timeline.
    pub async fn events_for(&self, ticket_reference: &str) -> laravel::Result<Vec<StoredEvent>> {
        let rows = Event::query()
            .filter(Event::ticket_reference.eq(ticket_reference))
            .order_by(Event::seq)
            .get()
            .await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// Every event in append order.
    pub async fn all_events(&self) -> laravel::Result<Vec<StoredEvent>> {
        let rows = Event::query().order_by(Event::seq).get().await?;
        Ok(rows.iter().map(from_model).collect())
    }

    pub async fn count(&self) -> laravel::Result<u64> {
        Event::query().count().await
    }
}
