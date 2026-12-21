//! Best-effort live message delivery (Phase E-1b; FLAG E-1b — additive
//! application glue inside the authorized boundary; `src/app.rs` untouched).
//!
//! E-1a logged `MessageInjected` events for the review-prompt and todo
//! send-message channels but did NOT deliver to the OpenCode session: driver
//! registration at the HTTP boundary was out of that part's scope. This glue
//! closes the gap: after the endpoint has recorded its event (the event shape
//! stays exactly as E-1a defined it — the parity source of truth), it
//! delivers the message to the ticket's OWNING agent session when there is
//! one to deliver to:
//!
//! - the ticket has an owning run (role `None` — the acceptance pairing
//!   record), AND
//! - the run is `Active` (the same targeting rule as
//!   [`AgentSupervisorService::inject_message`](crate::application::agent_supervisor::AgentSupervisorService::inject_message):
//!   a paused, stalled, or completed run is not executing and gets no live
//!   delivery), AND
//! - the run carries its OpenCode session id (pre-D-part-3b runs have none).
//!
//! **Fail-soft by contract**: delivery failure — no owning run, no session id,
//! run not active, OpenCode unreachable or rejecting, or even a database
//! failure while resolving the target — NEVER fails the request. The event
//! log remains the record of the message (the endpoints' responses are
//! unchanged); a failed attempt is logged at `warn` level. This is why the
//! glue does not go through `AgentSupervisorService::inject_message`: that
//! method hard-fails (502) without an active run + session and records its
//! own event detail, while these endpoints must keep their E-1a event shape
//! and stay fail-soft.
//!
//! The driver is constructed at the call site from its RESOLVED settings
//! (add-settings-page task 3.3: endpoint + model through the settings service,
//! db → env → default per use; timeout + password stay config/env tier) — the
//! `kanbyte:sweep` precedent (`src/console/sweep.rs`) — so NO container
//! registration in `src/app.rs` is needed: [`OpenCodeAdapter`] is a
//! stateless client, and resolving it through the container would add a
//! boundary change with no functional gain.
//!
//! Testing note: test applications have no owning runs, so these calls are
//! no-ops there (event-only behavior — exactly the pre-E-1b path).

use crate::application::settings::SettingsService;
use crate::domain::{RunStatus, SessionDriver, SessionId};
use crate::infra::opencode::OpenCodeAdapter;
use crate::infra::sqlite::artifacts::ArtifactRepository;
use crate::infra::sqlite::runs::AgentRunRepository;
use crate::infra::sqlite::todos::TodoRepository;

/// Delivers `message` to the owning KanByte agent's OpenCode session for
/// `ticket_reference`, fail-soft (module docs). Called by the review-prompt
/// endpoint after its event is recorded.
pub async fn deliver_to_owning_agent(ticket_reference: &str, message: &str) {
    let owning = AgentRunRepository
        .for_ticket(ticket_reference)
        .await
        .ok()
        .and_then(|runs| runs.into_iter().find(|run| run.role.is_none()));

    // No owning agent yet (or an unreadable runs table): event-only.
    let Some(run) = owning else {
        tracing::debug!(
            ticket = ticket_reference,
            "no owning agent run — message stays event-only"
        );
        return;
    };
    // Only the executing run receives live messages (inject_message's rule).
    if run.status != RunStatus::Active {
        tracing::debug!(
            ticket = ticket_reference,
            run = run.db_id,
            "owning run not active — message stays event-only"
        );
        return;
    }
    // Pre-D-part-3b runs carry no session id: nothing to inject into.
    let Some(session_id) = run.opencode_session_id.as_deref() else {
        tracing::debug!(
            ticket = ticket_reference,
            run = run.db_id,
            "owning run carries no OpenCode session — message stays event-only"
        );
        return;
    };

    // The endpoint + model pin resolve per use (task 3.3); a resolution
    // failure is fail-soft like every delivery failure — the event log
    // remains the record.
    let settings = SettingsService::new();
    let resolved = async {
        let api_url = settings.opencode_api_url().await?;
        let model = settings.opencode_model().await?;
        Ok::<_, laravel::Error>((api_url, model))
    }
    .await;
    let (api_url, model) = match resolved {
        Ok(pair) => pair,
        Err(error) => {
            tracing::warn!(
                ticket = ticket_reference,
                "settings resolution failed — the message stays event-only: {error}"
            );
            return;
        }
    };

    let mut driver = OpenCodeAdapter::from_resolved(api_url, model);
    match driver.send_prompt(&SessionId::new(session_id), message).await {
        Ok(()) => tracing::info!(
            ticket = ticket_reference,
            run = run.db_id,
            "message delivered to the owning agent session"
        ),
        Err(error) => tracing::warn!(
            ticket = ticket_reference,
            run = run.db_id,
            "message delivery to the owning agent failed — the event log remains the record: {error}"
        ),
    }
}

/// Delivers `message` to the owning agent of the todo's ticket, fail-soft
/// (module docs). Called by the todo send-message endpoint after its event is
/// recorded: the todo's artifact resolves the ticket reference (todos hang
/// off artifacts, artifacts off tickets).
pub async fn deliver_to_todo_owner(todo_id: &str, message: &str) {
    // The endpoint's own guards already 404 on an unknown todo; a failed
    // lookup here just means event-only.
    let Some(todo) = TodoRepository.find_by_todo_id(todo_id).await.ok().flatten() else {
        return;
    };
    let Some(artifact) = ArtifactRepository.find(todo.artifact_id).await.ok().flatten() else {
        return;
    };
    deliver_to_owning_agent(&artifact.ticket_reference, message).await;
}
