//! Event hub service (task 4.1; D1): the single emission path for every
//! captured event (history-and-event-log R1; design decision 5).
//!
//! Every state mutation in the application layer records its event through
//! [`EventLogService::record`] — the actor channel travels with every event,
//! and every `EventKind` variant (pause ≠ resume; spawn / archive / rename
//! distinct) is recordable individually. Other services (artifacts, stage
//! prompts, and later the pipeline engine) emit exclusively through this hub;
//! nothing else writes to the event log.
//!
//! The hub wraps the Phase C [`EventRepository`]. The domain `EventLog` trait
//! has no DB-backed impl (sync trait vs async repositories — see the
//! [`crate::application`] module docs); the trait remains the pure contract.

use crate::domain::{Actor, EventKind};
use crate::infra::sqlite::events::{EventRepository, StoredEvent};

/// Ticket reference for events that belong to no single ticket (stage prompt
/// versions are system-scoped audits). Stored as an empty string; such events
/// never appear in any ticket's History timeline.
pub const NO_TICKET_REFERENCE: &str = "";

/// The event hub: appends events and serves the History timeline. Append-only
/// by construction — there is no edit or delete path here, mirroring the
/// repository and the domain trait.
#[derive(Clone, Copy, Debug, Default)]
pub struct EventLogService {
    repository: EventRepository,
}

impl EventLogService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one event for a ticket, assigning the global sequence number and
    /// timestamp in the repository. This is the ONLY emission path: every
    /// state mutation records exactly one event here, with its actor channel.
    pub async fn record(
        &self,
        ticket_reference: &str,
        kind: EventKind,
        actor: Actor,
        detail: impl Into<String>,
    ) -> laravel::Result<StoredEvent> {
        self.repository.record(ticket_reference, kind, actor, detail).await
    }

    /// One ticket's events in append order — the History dropdown timeline.
    pub async fn events_for(&self, ticket_reference: &str) -> laravel::Result<Vec<StoredEvent>> {
        self.repository.events_for(ticket_reference).await
    }

    /// Every event in append order.
    pub async fn all_events(&self) -> laravel::Result<Vec<StoredEvent>> {
        self.repository.all_events().await
    }

    pub async fn count(&self) -> laravel::Result<u64> {
        self.repository.count().await
    }
}
