//! Append-only event log: the single source of truth for History and audits
//! (history-and-event-log R1; design decision 5).
//!
//! The trait deliberately exposes NO edit or delete path — events are append-only
//! and never edited or deleted. Every event type from history-and-event-log R1
//! is enumerated individually in [`EventKind`]: pause and resume are distinct
//! events, and sub-agent spawn, archive, and rename are distinct events. The
//! "14 categories" phrasing elsewhere is a documentation grouping convention only.

use std::time::SystemTime;

use super::ticket::Stage;

/// Actor channel for an event (history-and-event-log R1; GLOSSARY "Event").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
    HumanUi,
    OverseerAgent,
    KanByteAgent,
    Auto,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Actor::HumanUi => "human-UI",
            Actor::OverseerAgent => "Overseer-Agent",
            Actor::KanByteAgent => "KanByte agent",
            Actor::Auto => "auto",
        }
    }
}

/// Every captured event type, enumerated individually per history-and-event-log
/// R1. Mapping from the R1 categories: ticket creation → `TicketCreated`; human
/// green light → `HumanGreenLight`; every stage trigger with actor channel →
/// `StageTriggered(Stage)` (the stage is carried per trigger — including
/// in-place stage advancement and a step-back-to-Tasks rework on the same
/// ticket); artifact version append → `ArtifactVersionAppended`; stage prompt
/// version append → `StagePromptVersionAppended`; todo status change →
/// `TodoStatusChanged`; pause/resume → `Paused` and `Resumed` (separate
/// events); injected message → `MessageInjected`; sub-agent
/// spawn/archive/rename → `SubAgentSpawned`, `SubAgentArchived`,
/// `SubAgentRenamed` (separate events); reviewer sign-off iteration →
/// `ReviewerSignoffIteration`; stall detection → `StallDetected`;
/// stall-recovery attempt (nudge/retry/regenerate) →
/// `StallRecoveryAttempted`. The single-ticket lifecycle never mints successor
/// tickets and never closes a ticket mid-lifecycle, so the chain model's
/// ticket-close / rework-ticket-creation events are retired with it.
/// `ThinkingFallbackRecorded` covers the fallback event agent-integration R2
/// requires. `TicketSoftDeleted` and `TicketRestored` are beyond R1: they
/// satisfy the soft-delete lifecycle (both transitions logged).
/// `StageActionRefused` is also beyond R1: it satisfies the pipeline-
/// orchestration green-light gate (a refused spec generation logs a refusal
/// event) and the engine's auto-advance precondition refusals.
/// `AgentSpawnFailed` is beyond R1 too: the live-spawn fail-soft audit
/// (add-live-agent-spawn L7) — it audits an attempted spawn effect.
/// `OwningSessionArchived` is beyond R1 as well (add-agent-lifecycle-
/// archive): the Done-close terminal archival — one event per owning agent
/// session soft-archived when the ticket reaches Done.
/// `TodoCreated` and `TodoDescriptionUpdated` are beyond R1 as well
/// (add-todo-creation): todo creation and description edits are distinct
/// logged events, so History separates a todo being minted, an edit being
/// recorded on it, and a status move on it. `AgentRegistryChanged` and
/// `AgentAssigned` are beyond R1 too (add-agent-registry): the registry audit
/// (ticketless, like `ConfigChanged`) and the ticket's agent assignment
/// (ticket state, `{agent, previous}`). `SessionRecovered` is beyond R1 as
/// well (add-session-recovery): a session recovery — reconnect or restart —
/// logged on the ticket's History, `{action, run_id, session_id?, model?}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    TicketCreated,
    HumanGreenLight,
    StageTriggered(Stage),
    ArtifactVersionAppended,
    StagePromptVersionAppended,
    TodoStatusChanged,
    /// Todo creation (add-todo-creation) — a todo minted on the ticket's
    /// artifact with its initial content; logged on the OWNING ticket with
    /// the new todo id. Beyond history-and-event-log R1, additive (like
    /// `TicketSoftDeleted`).
    TodoCreated,
    /// Todo description edit (add-todo-creation D3) — a blocker or
    /// refinement recorded on the todo item WITHOUT forking the artifact
    /// version (D1); distinct from `TodoStatusChanged` so History separates
    /// an edit from a status move. Beyond history-and-event-log R1,
    /// additive.
    TodoDescriptionUpdated,
    Paused,
    Resumed,
    MessageInjected,
    SubAgentSpawned,
    SubAgentArchived,
    SubAgentRenamed,
    ReviewerSignoffIteration,
    /// Ticket soft delete (ticket-lifecycle R4; FLAG A) — deletion is status-only.
    TicketSoftDeleted,
    /// Ticket restore (ticket-lifecycle R4; FLAG A) — an inactive ticket returns to active.
    TicketRestored,
    StallDetected,
    StallRecoveryAttempted,
    ThinkingFallbackRecorded,
    /// Stage-action refusal (pipeline-orchestration R2; FLAG D2) — logged
    /// when an engine entry point refuses a stage action: spec generation
    /// attempted without the human green light (the spec-required refusal
    /// event), or an auto-advance attempt whose completion precondition is
    /// not met. Beyond history-and-event-log R1 like `TicketSoftDeleted`: a
    /// refusal audits an attempted trigger; it is not a state change.
    StageActionRefused,
    /// Failed live spawn audit (add-live-agent-spawn L7) — logged when a
    /// Go-triggered live agent spawn fails (OpenCode unreachable, herdr
    /// absent, driver error): the ticket transition stands and the failure
    /// is audited here instead of failing the request. Beyond
    /// history-and-event-log R1 like `StageActionRefused`: it audits an
    /// attempted effect, not a state change.
    AgentSpawnFailed,
    /// Settings change audit (add-settings-page D9) — every set/clear of a
    /// settings override, ticketless (system-scoped, like
    /// `StagePromptVersionAppended`), carrying `{key, old_value, new_value,
    /// old_source, new_source}` in the detail. Beyond history-and-event-log
    /// R1: configuration history is settings-scoped, not ticket history.
    ConfigChanged,
    /// Done-close owning-session archival (add-agent-lifecycle-archive D5) —
    /// logged on the ticket's History when its LIFETIME owning agent's
    /// OpenCode session was soft-archived at the Done close, carrying the
    /// session identity in the detail with the transition's actor. Beyond
    /// history-and-event-log R1: it audits the terminal archival effect on
    /// the OpenCode server. The sub-agent archival (stage rosters + the
    /// final roster) keeps using `SubAgentArchived` — one act, one kind.
    OwningSessionArchived,
    /// Agent registry audit (add-agent-registry D2) — every create/update/
    /// remove of a registry entry, ticketless (system-scoped, like
    /// `ConfigChanged`), carrying `{action, name, fields}` in the detail with
    /// the request's actor channel. The registry is configuration, not ticket
    /// state. Beyond history-and-event-log R1, additive.
    AgentRegistryChanged,
    /// Ticket agent assignment (add-agent-registry D3) — logged on the
    /// ticket's History when `POST /api/tickets/{ref}/assign-agent` sets or
    /// clears the ticket's assigned agent, carrying `{agent, previous}`.
    /// Assignment IS ticket state, so it rides the ticket's timeline. Beyond
    /// history-and-event-log R1, additive.
    AgentAssigned,
    /// Session recovery (add-session-recovery D8) — logged on the ticket's
    /// History when a session is recovered: `reconnected` (the run's
    /// available session re-bound to a fresh herdr tab) or `restarted` (a
    /// fresh session on the chosen model or the pin chain re-paired as a new
    /// run record), carrying `{action, run_id, session_id?, model?}`.
    /// Beyond history-and-event-log R1, additive — one kind covers both
    /// recovery doors; the `action` field separates them.
    SessionRecovered,
}

/// An appended event. Private fields with read-only accessors: once appended,
/// an event is never edited (history-and-event-log R1). The log assigns `seq`
/// and `occurred_at` on append.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    seq: u64,
    occurred_at: SystemTime,
    ticket_reference: String,
    kind: EventKind,
    actor: Actor,
    detail: String,
}

impl Event {
    /// Materialize an appended event from its caller-supplied fields (FLAG B).
    ///
    /// Contract: `seq` and `at` are the log-assigned global append order and
    /// append timestamp — an [`EventLog`] implementation assigns them once, on
    /// append, and never renumbers; the constructor performs no validation and
    /// assigns nothing itself. This is the only way to build an `Event` outside
    /// `src/domain/`, so a DB-backed log can return the domain type from its
    /// append path while storage keeps its own row identity. Pure: no framework
    /// or infrastructure types (design decision 13).
    pub fn record(new: NewEvent, seq: u64, at: SystemTime) -> Event {
        Event {
            seq,
            occurred_at: at,
            ticket_reference: new.ticket_reference,
            kind: new.kind,
            actor: new.actor,
            detail: new.detail,
        }
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }
    pub fn occurred_at(&self) -> SystemTime {
        self.occurred_at
    }
    pub fn ticket_reference(&self) -> &str {
        &self.ticket_reference
    }
    pub fn kind(&self) -> EventKind {
        self.kind
    }
    pub fn actor(&self) -> Actor {
        self.actor
    }
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

/// Caller-supplied event fields; `seq` and `occurred_at` are assigned by the log.
#[derive(Clone, Debug)]
pub struct NewEvent {
    pub ticket_reference: String,
    pub kind: EventKind,
    pub actor: Actor,
    pub detail: String,
}

impl NewEvent {
    pub fn new(ticket_reference: impl Into<String>, kind: EventKind, actor: Actor, detail: impl Into<String>) -> Self {
        Self {
            ticket_reference: ticket_reference.into(),
            kind,
            actor,
            detail: detail.into(),
        }
    }
}

pub trait EventLog {
    /// Append an event, assigning the next sequence number and timestamp.
    /// This is the ONLY write path on the trait — there is no update or
    /// delete method, by design (history-and-event-log R1).
    fn append(&mut self, event: NewEvent) -> Event;

    /// One ticket's events in append order — the History dropdown timeline.
    fn events_for(&self, ticket_reference: &str) -> Vec<&Event>;

    /// Every event in append order.
    fn all_events(&self) -> Vec<&Event>;

    fn event_count(&self) -> usize {
        self.all_events().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct InMemoryEventLog {
        events: Vec<Event>,
    }

    impl InMemoryEventLog {
        fn new() -> Self {
            Self { events: Vec::new() }
        }
    }

    impl EventLog for InMemoryEventLog {
        fn append(&mut self, event: NewEvent) -> Event {
            let stored = Event {
                seq: self.events.len() as u64 + 1,
                occurred_at: SystemTime::now(),
                ticket_reference: event.ticket_reference,
                kind: event.kind,
                actor: event.actor,
                detail: event.detail,
            };
            self.events.push(stored.clone());
            stored
        }

        fn events_for(&self, ticket_reference: &str) -> Vec<&Event> {
            self.events
                .iter()
                .filter(|event| event.ticket_reference == ticket_reference)
                .collect()
        }

        fn all_events(&self) -> Vec<&Event> {
            self.events.iter().collect()
        }
    }

    /// Every event type from history-and-event-log R1, individually: the R1
    /// categories mapped to their variants, with pause/resume and
    /// spawn/archive/rename kept separate and every stage trigger covered.
    fn all_r1_event_kinds() -> Vec<EventKind> {
        vec![
            EventKind::TicketCreated,
            EventKind::HumanGreenLight,
            EventKind::StageTriggered(Stage::Brief),
            EventKind::StageTriggered(Stage::Spec),
            EventKind::StageTriggered(Stage::Tasks),
            EventKind::StageTriggered(Stage::Review),
            EventKind::StageTriggered(Stage::Test),
            EventKind::StageTriggered(Stage::Done),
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
            EventKind::StallDetected,
            EventKind::StallRecoveryAttempted,
            EventKind::ThinkingFallbackRecorded,
        ]
    }

    #[test]
    fn appends_are_append_only_and_never_mutate_earlier_events() {
        let mut log = InMemoryEventLog::new();

        let first = log.append(NewEvent::new(
            "KB-1",
            EventKind::TicketCreated,
            Actor::KanByteAgent,
            "brief",
        ));
        let snapshot_before = log.all_events();
        assert_eq!(snapshot_before.len(), 1);

        log.append(NewEvent::new("KB-1", EventKind::HumanGreenLight, Actor::HumanUi, ""));
        log.append(NewEvent::new(
            "KB-2",
            EventKind::TicketCreated,
            Actor::OverseerAgent,
            "spec",
        ));

        assert_eq!(log.event_count(), 3);
        assert_eq!(log.all_events()[0], &first);
        let seqs: Vec<u64> = log.all_events().iter().map(|event| event.seq()).collect();
        assert_eq!(seqs, [1, 2, 3]);

        for pair in log.all_events().windows(2) {
            assert!(pair[1].occurred_at() >= pair[0].occurred_at());
        }
    }

    #[test]
    fn history_filters_by_ticket_in_append_order() {
        let mut log = InMemoryEventLog::new();
        log.append(NewEvent::new("KB-1", EventKind::TicketCreated, Actor::KanByteAgent, ""));
        log.append(NewEvent::new("KB-2", EventKind::TicketCreated, Actor::KanByteAgent, ""));
        log.append(NewEvent::new("KB-1", EventKind::HumanGreenLight, Actor::HumanUi, ""));
        log.append(NewEvent::new(
            "KB-1",
            EventKind::StageTriggered(Stage::Spec),
            Actor::Auto,
            "",
        ));

        let kb1: Vec<EventKind> = log.events_for("KB-1").iter().map(|event| event.kind()).collect();
        assert_eq!(
            kb1,
            [
                EventKind::TicketCreated,
                EventKind::HumanGreenLight,
                EventKind::StageTriggered(Stage::Spec),
            ]
        );
        assert_eq!(log.events_for("KB-9").len(), 0);
    }

    #[test]
    fn every_r1_event_kind_is_individually_recordable() {
        let mut log = InMemoryEventLog::new();

        for (index, kind) in all_r1_event_kinds().into_iter().enumerate() {
            let stored = log.append(NewEvent::new("KB-1", kind, Actor::Auto, ""));
            assert_eq!(stored.kind(), kind);
            assert_eq!(stored.seq(), index as u64 + 1);
        }

        let stored_kinds: Vec<EventKind> = log.all_events().iter().map(|event| event.kind()).collect();
        assert_eq!(stored_kinds, all_r1_event_kinds());
        assert_eq!(stored_kinds.len(), 21);
    }

    #[test]
    fn pause_resume_and_sub_agent_lifecycle_are_distinct_events() {
        assert_ne!(EventKind::Paused, EventKind::Resumed);
        assert_ne!(EventKind::SubAgentSpawned, EventKind::SubAgentArchived);
        assert_ne!(EventKind::SubAgentSpawned, EventKind::SubAgentRenamed);
        assert_ne!(EventKind::SubAgentArchived, EventKind::SubAgentRenamed);

        let mut log = InMemoryEventLog::new();
        log.append(NewEvent::new("KB-1", EventKind::Paused, Actor::HumanUi, "todo-1"));
        log.append(NewEvent::new("KB-1", EventKind::Resumed, Actor::HumanUi, "todo-1"));
        log.append(NewEvent::new(
            "KB-1",
            EventKind::SubAgentSpawned,
            Actor::KanByteAgent,
            "KB-1 Tasks TASK-EXECUTOR",
        ));
        log.append(NewEvent::new(
            "KB-1",
            EventKind::SubAgentRenamed,
            Actor::KanByteAgent,
            "KB-1 Tasks TASK-EXECUTOR",
        ));
        log.append(NewEvent::new(
            "KB-1",
            EventKind::SubAgentArchived,
            Actor::KanByteAgent,
            "KB-1 Tasks TASK-EXECUTOR",
        ));

        let kinds: Vec<EventKind> = log.events_for("KB-1").iter().map(|event| event.kind()).collect();
        assert_eq!(kinds.len(), 5);
        assert!(kinds.windows(2).all(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn stage_triggers_carry_the_stage_and_actor_channel() {
        let mut log = InMemoryEventLog::new();

        for (stage, actor) in [
            (Stage::Spec, Actor::HumanUi),
            (Stage::Tasks, Actor::OverseerAgent),
            (Stage::Review, Actor::KanByteAgent),
            (Stage::Test, Actor::Auto),
        ] {
            let stored = log.append(NewEvent::new("KB-1", EventKind::StageTriggered(stage), actor, ""));
            assert_eq!(stored.kind(), EventKind::StageTriggered(stage));
            assert_eq!(stored.actor(), actor);
        }
    }

    #[test]
    fn all_actor_channels_round_trip() {
        let mut log = InMemoryEventLog::new();

        for actor in [Actor::HumanUi, Actor::OverseerAgent, Actor::KanByteAgent, Actor::Auto] {
            let stored = log.append(NewEvent::new("KB-1", EventKind::TicketCreated, actor, ""));
            assert_eq!(stored.actor(), actor);
        }

        assert_eq!(Actor::HumanUi.as_str(), "human-UI");
        assert_eq!(Actor::OverseerAgent.as_str(), "Overseer-Agent");
        assert_eq!(Actor::KanByteAgent.as_str(), "KanByte agent");
        assert_eq!(Actor::Auto.as_str(), "auto");
    }

    #[test]
    fn event_details_and_references_are_preserved() {
        let mut log = InMemoryEventLog::new();
        log.append(NewEvent::new(
            "KB-1",
            EventKind::TodoStatusChanged,
            Actor::Auto,
            "todo-1 future -> in-progress",
        ));
        log.append(NewEvent::new(
            "KB-1",
            EventKind::ArtifactVersionAppended,
            Actor::KanByteAgent,
            "spec v2",
        ));

        let events = log.events_for("KB-1");
        assert_eq!(events[0].detail(), "todo-1 future -> in-progress");
        assert_eq!(events[1].detail(), "spec v2");
        assert_eq!(events[0].ticket_reference(), "KB-1");
    }

    #[test]
    fn ticket_soft_delete_and_restore_are_distinct_recordable_events() {
        // FLAG A: ticket-lifecycle requires both transitions logged, and
        // they are distinct events (a restore is not a soft delete).
        assert_ne!(EventKind::TicketSoftDeleted, EventKind::TicketRestored);
        assert_ne!(EventKind::TicketSoftDeleted, EventKind::StageTriggered(Stage::Done));

        let mut log = InMemoryEventLog::new();
        let deleted = log.append(NewEvent::new("KB-1", EventKind::TicketSoftDeleted, Actor::HumanUi, ""));
        let restored = log.append(NewEvent::new(
            "KB-1",
            EventKind::TicketRestored,
            Actor::OverseerAgent,
            "",
        ));

        assert_eq!(deleted.kind(), EventKind::TicketSoftDeleted);
        assert_eq!(restored.kind(), EventKind::TicketRestored);
        assert_eq!(
            log.events_for("KB-1")
                .iter()
                .map(|event| event.kind())
                .collect::<Vec<_>>(),
            [EventKind::TicketSoftDeleted, EventKind::TicketRestored]
        );
    }

    #[test]
    fn stage_action_refusal_is_a_distinct_recordable_event() {
        // FLAG D2: pipeline-orchestration requires a refusal event when
        // spec generation is attempted without the human green light. The
        // refusal is distinct from every state-change event and carries the
        // actor channel of the refused attempt.
        assert_ne!(EventKind::StageActionRefused, EventKind::StageTriggered(Stage::Spec));
        assert_ne!(EventKind::StageActionRefused, EventKind::HumanGreenLight);

        let mut log = InMemoryEventLog::new();
        let refused = log.append(NewEvent::new(
            "KB-1",
            EventKind::StageActionRefused,
            Actor::HumanUi,
            "create spec refused: brief not green-lit",
        ));

        assert_eq!(refused.kind(), EventKind::StageActionRefused);
        assert_eq!(refused.actor(), Actor::HumanUi);
        assert_eq!(refused.detail(), "create spec refused: brief not green-lit");
        assert_eq!(
            log.events_for("KB-1")
                .iter()
                .map(|event| event.kind())
                .collect::<Vec<_>>(),
            [EventKind::StageActionRefused]
        );
    }

    #[test]
    fn todo_creation_and_description_edits_are_distinct_recordable_events() {
        // add-todo-creation: creation and description edits are distinct
        // events, and neither is a status change (History separates a todo
        // being minted, an edit recorded on it, and a status move on it).
        assert_ne!(EventKind::TodoCreated, EventKind::TodoDescriptionUpdated);
        assert_ne!(EventKind::TodoCreated, EventKind::TodoStatusChanged);
        assert_ne!(EventKind::TodoDescriptionUpdated, EventKind::TodoStatusChanged);

        let mut log = InMemoryEventLog::new();
        let created = log.append(NewEvent::new(
            "KB-1",
            EventKind::TodoCreated,
            Actor::KanByteAgent,
            "todo todo-1 created",
        ));
        let edited = log.append(NewEvent::new(
            "KB-1",
            EventKind::TodoDescriptionUpdated,
            Actor::KanByteAgent,
            "todo todo-1 description updated: BLOCKED: the schema is missing",
        ));

        assert_eq!(created.kind(), EventKind::TodoCreated);
        assert_eq!(edited.kind(), EventKind::TodoDescriptionUpdated);
        assert_eq!(
            log.events_for("KB-1")
                .iter()
                .map(|event| event.kind())
                .collect::<Vec<_>>(),
            [EventKind::TodoCreated, EventKind::TodoDescriptionUpdated]
        );
    }

    #[test]
    fn session_recovery_is_a_recordable_event_distinguished_by_action() {
        // add-session-recovery D8: one additive kind covers both recovery
        // doors; the detail's `action` field separates reconnect from restart.
        let mut log = InMemoryEventLog::new();
        let reconnected = log.append(NewEvent::new(
            "KB-1",
            EventKind::SessionRecovered,
            Actor::HumanUi,
            r#"{"action":"reconnected","run_id":"run-1","session_id":"ses_1"}"#,
        ));
        let restarted = log.append(NewEvent::new(
            "KB-1",
            EventKind::SessionRecovered,
            Actor::HumanUi,
            r#"{"action":"restarted","run_id":"run-2","session_id":"ses_2","model":"llama-local/qwen4"}"#,
        ));

        assert_eq!(reconnected.kind(), EventKind::SessionRecovered);
        assert_eq!(restarted.kind(), EventKind::SessionRecovered);
        assert_eq!(
            log.events_for("KB-1")
                .iter()
                .map(|event| event.kind())
                .collect::<Vec<_>>(),
            [EventKind::SessionRecovered, EventKind::SessionRecovered]
        );
    }

    #[test]
    fn record_constructor_materializes_a_stored_event_with_log_assigned_fields() {
        // FLAG B: the public constructor is the only Event builder outside
        // src/domain/; seq/at come from the log, fields come from the NewEvent.
        let at = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let event = Event::record(
            NewEvent::new("KB-7", EventKind::TicketSoftDeleted, Actor::Auto, "cleanup"),
            42,
            at,
        );

        assert_eq!(event.seq(), 42);
        assert_eq!(event.occurred_at(), at);
        assert_eq!(event.ticket_reference(), "KB-7");
        assert_eq!(event.kind(), EventKind::TicketSoftDeleted);
        assert_eq!(event.actor(), Actor::Auto);
        assert_eq!(event.detail(), "cleanup");
    }
}
