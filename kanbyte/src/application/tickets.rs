//! Ticket service (Phase E-1a): the application glue the ticket endpoints
//! need beyond the pipeline engine — list/get, content update, confirmed
//! soft delete/restore, the stage-grouped board, and the review-prompt
//! channel (board-ui R4).
//!
//! FLAG E1a: additive application module. The pipeline engine owns chain
//! mechanics (green light, triggers, outcomes); this service owns the
//! ticket-resource surface around it. Every mutation here either goes
//! through the Phase C repository (which records its event — soft delete /
//! restore) or through the event hub directly (the review prompt).
//!
//! Guard rules (mirroring the engine's `require_actionable`):
//!
//! - **Done is terminal** (ticket-lifecycle R5): no action is accepted —
//!   409 on update/delete/review-prompt. Data stays queryable (list/get/
//!   history always work).
//! - **Inactive (soft-deleted)**: restore before acting — 422.
//! - **Closed** tickets remain content-editable: closure is not terminality;
//!   only Done and Inactive refuse actions.

use crate::application::event_log::EventLogService;
use crate::domain::{Actor, AgentRepository, EventKind, Stage, Ticket as TicketTrait};
use crate::infra::sqlite::agent_registry::SqliteAgentRepository;
use crate::infra::sqlite::tickets::{TicketContentUpdate, TicketRepository, TicketView};
use serde_json::json;

/// The ticket service: the ticket-resource endpoint surface (list/get/
/// update/delete/restore/board/review-prompt).
#[derive(Clone, Copy, Debug, Default)]
pub struct TicketService {
    tickets: TicketRepository,
    /// The agent registry (add-agent-registry D3): the assign-agent write
    /// path validates the assigned name against it (404 unknown) — concrete
    /// repository dependency, the house pattern.
    agents: SqliteAgentRepository,
    events: EventLogService,
}

impl TicketService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every ticket, oldest first — inactive tickets included (soft-deleted
    /// data stays fully queryable; the board filters them out).
    pub async fn list(&self) -> laravel::Result<Vec<TicketView>> {
        self.tickets.all().await
    }

    /// One ticket by its stable reference, or 404.
    pub async fn get(&self, reference: &str) -> laravel::Result<TicketView> {
        self.tickets
            .find_by_reference(reference)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {reference} does not exist")))
    }

    /// Content update (title/description/tags — at least one field required).
    /// Refused on Done (409, terminal) and inactive (422, restore first).
    pub async fn update(&self, reference: &str, content: TicketContentUpdate) -> laravel::Result<TicketView> {
        let ticket = self.get(reference).await?;
        self.require_actionable(&ticket)?;
        if content.title.is_none() && content.description.is_none() && content.tags.is_none() {
            return Err(laravel::abort_with(
                422,
                format!("updating {reference} requires at least one of title/description/tags"),
            ));
        }
        self.tickets.update_content(reference, &content).await
    }

    /// Confirmed soft delete (ticket-lifecycle R4): the endpoint IS the
    /// confirmed action — the UI confirmation popup (Phase F) is client-side;
    /// dismissing it simply never calls this endpoint (no call, no event —
    /// the "unconfirmed delete is refused" scenario). Sets status `Inactive`
    /// and logs `TicketSoftDeleted` (the repository does both in one
    /// transaction). Idempotent: an already-inactive ticket returns as-is
    /// without a second event. Refused on Done (409 — terminal).
    pub async fn soft_delete(&self, reference: &str, actor: Actor) -> laravel::Result<TicketView> {
        let ticket = self.get(reference).await?;
        if ticket.is_terminal() {
            return Err(laravel::abort_with(
                409,
                format!("ticket {reference} is Done — Done is terminal, no further action is accepted"),
            ));
        }
        if ticket.is_inactive() {
            return Ok(ticket);
        }
        self.tickets.soft_delete(reference, actor).await
    }

    /// Restore an inactive ticket (ticket-lifecycle R4): back to active
    /// (`Pending` — the lifecycle's re-entry state), logged as
    /// `TicketRestored` (repository, one transaction). Refused on any
    /// non-inactive ticket (409).
    pub async fn restore(&self, reference: &str, actor: Actor) -> laravel::Result<TicketView> {
        let ticket = self.get(reference).await?;
        if !ticket.is_inactive() {
            return Err(laravel::abort_with(
                409,
                format!("only an inactive ticket restores; {reference} is {:?}", ticket.status),
            ));
        }
        self.tickets.restore(reference, actor).await
    }

    /// The board view (board-ui R1): tickets grouped by current stage, in
    /// pipeline order, inactive tickets excluded, optional exact tag filter.
    /// Returns the flat, ordered ticket list — the board handler groups it
    /// into stage columns.
    pub async fn board(&self, tag: Option<&str>) -> laravel::Result<Vec<TicketView>> {
        let mut tickets: Vec<TicketView> = self
            .tickets
            .all()
            .await?
            .into_iter()
            .filter(|ticket| !ticket.is_inactive())
            .filter(|ticket| tag.is_none_or(|tag| ticket.tags().iter().any(|existing| existing == tag)))
            .collect();
        tickets.sort_by_key(|ticket| (stage_rank(ticket.stage), ticket.db_id));
        Ok(tickets)
    }

    /// The review-prompt channel (board-ui R4/F8): a central prompt to the
    /// owning KanByte agent to review and edit the ticket. The submitted
    /// text is logged as a `MessageInjected` event on the ticket — the
    /// parity surface both paths share (design decision 9).
    ///
    /// FLAG E1a → E-1b (documented decisions): this service layer records
    /// the event ONLY — the parity surface both paths share (design decision
    /// 9) and the ticket's source of truth (history-and-event-log). Phase
    /// E-1b adds best-effort live delivery ABOVE this layer: the handler
    /// calls [`deliver_to_owning_agent`](crate::application::delivery::deliver_to_owning_agent)
    /// after the event is recorded (fail-soft — the event log remains the
    /// record). The run-level delivery path
    /// ([`AgentSupervisorService::inject_message`](crate::application::agent_supervisor::AgentSupervisorService::inject_message))
    /// remains the service-level capability. Both paths (UI and API) hit
    /// this same method, so the parity invariant holds.
    pub async fn review_prompt(&self, reference: &str, message: &str, actor: Actor) -> laravel::Result<TicketView> {
        let ticket = self.get(reference).await?;
        self.require_actionable(&ticket)?;
        self.events
            .record(
                reference,
                EventKind::MessageInjected,
                actor,
                format!("review prompt to the owning KanByte agent: {message}"),
            )
            .await?;
        Ok(ticket)
    }

    /// The update-prompt channel (board-ui R3/F3; adjudicated E2-FLAG-1):
    /// the prompt the Update control sends to the agent executing this
    /// ticket (Tasks/Review/Test cards) — distinct from the review-prompt
    /// channel (R4: a review/edit request to the OWNING agent); reusing
    /// review-prompt would log a misleading detail for an update
    /// instruction. The submitted text is logged as a `MessageInjected`
    /// event with the update-specific detail on the ticket — the parity
    /// surface both paths share (design decision 9).
    ///
    /// Same layering as [`review_prompt`](Self::review_prompt): this service
    /// records the event ONLY; the handler adds the best-effort live
    /// delivery above it (fail-soft — the event log remains the record).
    /// Both paths (UI and API) hit this same method, so the parity invariant
    /// holds.
    pub async fn update_prompt(&self, reference: &str, message: &str, actor: Actor) -> laravel::Result<TicketView> {
        let ticket = self.get(reference).await?;
        self.require_actionable(&ticket)?;
        self.events
            .record(
                reference,
                EventKind::MessageInjected,
                actor,
                format!("update prompt to the executing agent: {message}"),
            )
            .await?;
        Ok(ticket)
    }

    /// Ticket agent assignment (add-agent-registry D3): sets or clears the
    /// ticket's assigned agent (a registry name; `None` unassigns). Guards:
    /// 404 unknown ticket ([`get`](Self::get)), 404 unknown agent (a non-empty
    /// name must exist in the registry), 409 Done (terminal). The assignment
    /// writes the plain column ([`set_assigned_agent`](TicketRepository::
    /// set_assigned_agent)); this method adds the guards + the `agent_assigned`
    /// event on the ticket's History carrying `{agent, previous}` —
    /// assignment IS ticket state, so it rides the timeline. Idempotent: an
    /// assignment that changes nothing returns as-is WITHOUT a second event
    /// (the soft-delete precedent).
    pub async fn assign_agent(
        &self,
        reference: &str,
        agent: Option<String>,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let ticket = self.get(reference).await?;
        if ticket.is_terminal() {
            return Err(laravel::abort_with(
                409,
                format!(
                    "ticket {} is Done — Done is terminal, no further action is accepted",
                    ticket.reference()
                ),
            ));
        }
        // The assigned name must exist in the registry (404 unknown) — the
        // empty-clears convention already turned "" into `None` (unassign),
        // and an unassign never needs a registry lookup.
        if let Some(name) = &agent {
            self.agents
                .get(name)
                .await
                .map_err(|error| laravel::abort_with(500, error.to_string()))?
                .ok_or_else(|| laravel::abort_with(404, format!("agent {name} is not registered")))?;
        }

        let previous = ticket.assigned_agent.clone();
        if previous == agent {
            // Idempotent: the assignment stands as-is, no second event.
            return Ok(ticket);
        }
        let updated = self.tickets.set_assigned_agent(reference, agent.clone()).await?;
        let detail = json!({
            "agent": agent,
            "previous": previous,
        });
        self.events
            .record(reference, EventKind::AgentAssigned, actor, detail.to_string())
            .await?;
        Ok(updated)
    }

    /// The engine's actionable rule for ticket-resource mutations: Done
    /// refuses (409 — terminal), inactive refuses (422 — restore first).
    fn require_actionable(&self, ticket: &TicketView) -> laravel::Result<()> {
        if ticket.is_terminal() {
            return Err(laravel::abort_with(
                409,
                format!(
                    "ticket {} is Done — Done is terminal, no further action is accepted",
                    ticket.reference()
                ),
            ));
        }
        if ticket.is_inactive() {
            return Err(laravel::abort_with(
                422,
                format!(
                    "ticket {} is inactive (soft-deleted); restore it before acting on it",
                    ticket.reference()
                ),
            ));
        }
        Ok(())
    }
}

/// Pipeline order for board grouping (board-ui R1 columns).
fn stage_rank(stage: Stage) -> u8 {
    match stage {
        Stage::Brief => 0,
        Stage::Spec => 1,
        Stage::Tasks => 2,
        Stage::Review => 3,
        Stage::Test => 4,
        Stage::Done => 5,
    }
}
