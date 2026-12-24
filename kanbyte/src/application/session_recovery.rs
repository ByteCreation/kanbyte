//! Session recovery (add-session-recovery D2–D4, D8): the two parity
//! endpoints' service layer — `POST /api/tickets/{ref}/reconnect-session`
//! and `POST /api/tickets/{ref}/restart-session`. An incomplete ticket's
//! session gets a recovery path: RECONNECT restores the binding of a
//! still-available session (no recreation, no prompt); RESTART recreates the
//! session on the chosen model or the pin chain and re-pairs it as a new run
//! record carrying the ticket history (the supervisor's regeneration pattern —
//! [`AgentSupervisorService::create_regenerated_run`], which also restores
//! the herdr tab, D5).
//!
//! Decisions taken here (design D2–D4, D8):
//!
//! - **Guards** (D2): 404 unknown ticket/run (a run must belong to the
//!   ticket), 409 Done (terminal — the `require_actionable` pattern) and
//!   inactive (restore first), reconnect additionally 409 when the session is
//!   unavailable (the UI then offers restart) or the run carries no session.
//!   The malformed-model 422 is input validation and lives at the HTTP
//!   boundary (the handler validates the body's `model` before building the
//!   driver; the registry's pin rule is the one rule).
//! - **Reconnect semantics** (D3): the run's `opencode_session_id` is checked
//!   available ([`SessionDriver::session_available`], fail-soft); the herdr
//!   tab is (re)opened in the ticket's workspace and attached to the run (a
//!   stale handle is cleared first). NO new prompt — a reconnected session
//!   keeps its context. Idempotent: already bound + available → success
//!   no-op, no duplicate event. Herdr failure is fail-soft by the port's
//!   design (infallible; the real adapter degrades and warns) — the run's
//!   session binding is the durable part.
//! - **Restart semantics** (D4): a fresh session on the driver's model (the
//!   caller resolved it: the body's choice or the pin chain — add-agent-
//!   registry D3), a NEW run record (same ticket reference + role, the run's
//!   existing session name — the name reuse is INTENTIONAL, D8) prompted with
//!   the ticket history, and the herdr tab in the ticket's workspace. The old
//!   run record stays (history — regeneration duplicates nothing but the
//!   run). Fail-soft: a herdr failure never fails the restart.
//! - **One event kind** (D8): `session_recovered` — `{action: "reconnected",
//!   run_id, session_id}` / `{action: "restarted", run_id, session_id,
//!   model?}` — on the ticket's History; the `action` field separates the two
//!   doors.
//!
//! The generic `_with` cores carry the herdr port `+ Send` (the handler
//! future's bound, the Go path's pattern); the handler entries build the
//! adapters from the resolved settings (the live-spawn pattern).

use crate::application::agent_supervisor::AgentSupervisorService;
use crate::application::event_log::EventLogService;
use crate::domain::{Actor, AgentRun, EventKind, Herdr, SessionDriver, SessionId, TabLiveness, Ticket as TicketTrait};
use crate::infra::sqlite::runs::{AgentRunRepository, AgentRunView};
use crate::infra::sqlite::tickets::TicketRepository;
use serde_json::json;

/// The session-recovery service: the reconnect/restart cores over the Phase C
/// repositories + the supervisor's regeneration pattern. State changes go
/// through the repositories; the audit goes through [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SessionRecoveryService {
    runs: AgentRunRepository,
    tickets: TicketRepository,
    events: EventLogService,
    supervisor: AgentSupervisorService,
}

impl SessionRecoveryService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reconnect a ticket's session (D3): restore the binding of the run's
    /// still-available session — no recreation, no prompt. The run's session
    /// is checked available first (409 unavailable — the UI offers restart);
    /// an already-bound run is an idempotent success no-op (no duplicate tab,
    /// no duplicate event). Proceeding clears any stale handle, opens the tab
    /// in the ticket's workspace bound to the session, attaches it to the run,
    /// and logs one `session_recovered` event (`{action: "reconnected"}`).
    ///
    /// `run_id` targets one run of the ticket; `None` defaults to the
    /// ticket's owning run (role `None`).
    pub async fn reconnect_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        run_id: Option<i64>,
        actor: Actor,
    ) -> laravel::Result<AgentRunView> {
        let run = self.resolve_target(ticket_ref, run_id).await?;

        // D2 — the run must carry a session to reconnect to.
        let Some(session_id) = run.opencode_session_id.clone() else {
            return Err(laravel::abort_with(
                409,
                format!(
                    "run #{} carries no OpenCode session — nothing to reconnect; start a new session instead",
                    run.db_id
                ),
            ));
        };

        // D1/D3 — the availability check the owner's request names: fail-soft
        // (an unavailable session refuses reconnect; restart is the path).
        if !driver.session_available(&SessionId::new(session_id.clone())).await {
            return Err(laravel::abort_with(
                409,
                format!(
                    "run #{}'s session {} is unavailable — restart with a fresh session instead",
                    run.db_id, session_id
                ),
            ));
        }

        // D3 — idempotent no-op ONLY when the bound tab is genuinely live in
        // herdr. A stale recorded handle (the tab was closed in herdr) must
        // fall through to the restore path below — the spec scenario: a
        // reconnect reopens the tab and logs the event. A probe we cannot run
        // (herdr down → `Unknown`) conservatively trusts the handle, so a
        // degraded herdr keeps the old handle-based no-op. The probe is
        // stateless (herdr holds the truth), so a fresh per-request adapter
        // answers it correctly.
        if run.herdr_tab().is_some() {
            match herdr.tab_liveness(ticket_ref, &run.session_name) {
                TabLiveness::Live | TabLiveness::Unknown => return Ok(run),
                TabLiveness::Gone => {} // stale handle — fall through to restore.
            }
        }

        // D3 — restore the binding: a stale handle clears first (defensive —
        // the guard above leaves none on this path), the tab opens in the
        // ticket's workspace bound to the session, and the run carries it.
        // The herdr port is infallible (fail-soft by design): the re-pairing
        // stands even when the adapter degrades.
        self.runs.clear_herdr_tab(run.db_id).await?;
        let workspace = herdr.ensure_workspace(ticket_ref);
        let tab = herdr.open_tab_in_workspace(workspace, &run.session_name, &session_id);
        let run = self.runs.attach_herdr_tab(run.db_id, tab).await?;

        let detail = json!({
            "action": "reconnected",
            "run_id": run.db_id,
            "session_id": session_id,
        });
        self.events
            .record(ticket_ref, EventKind::SessionRecovered, actor, detail.to_string())
            .await?;
        Ok(run)
    }

    /// Restart a ticket's session (D4): a fresh session on the driver's model
    /// (the caller resolved it — the body's choice or the pin chain), a NEW
    /// run record carrying the ticket history (the supervisor's regeneration
    /// pattern — same ticket reference + role, the run's existing session
    /// name), and the herdr tab in the ticket's workspace. The old run record
    /// stays (history). Fail-soft: a herdr failure never fails the restart.
    /// Logs one `session_recovered` event (`{action: "restarted", model?}`).
    ///
    /// `model` is the model the driver was built with (the body's choice or
    /// the resolved pin) — recorded in the event detail; `None` (server
    /// default) omits the field. `run_id` targets the run to restart; `None`
    /// defaults to the ticket's owning run.
    pub async fn restart_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        run_id: Option<i64>,
        model: Option<&str>,
        actor: Actor,
    ) -> laravel::Result<AgentRunView> {
        let run = self.resolve_target(ticket_ref, run_id).await?;

        // D4 — the regeneration pattern, the supervisor's own: fresh session
        // (the driver's model), ticket-history prompt, new run record, herdr
        // tab (D5 — fail-soft inside).
        let new_run = self
            .supervisor
            .create_regenerated_run(driver, herdr, &run)
            .await
            .map_err(|error| laravel::abort_with(502, format!("session restart failed for {ticket_ref}: {error}")))?;

        let mut detail = json!({
            "action": "restarted",
            "run_id": new_run.db_id,
            "session_id": new_run.opencode_session_id,
        });
        if let Some(model) = model {
            detail["model"] = json!(model);
        }
        self.events
            .record(ticket_ref, EventKind::SessionRecovered, actor, detail.to_string())
            .await?;
        Ok(new_run)
    }

    /// The shared guard + resolution path (D2): the ticket must exist (404)
    /// and be actionable — Done refuses (409, terminal), inactive refuses
    /// (422, restore first); the target run must exist (404) and belong to
    /// the ticket (404). `run_id` `None` defaults to the ticket's owning run
    /// (role `None` — the acceptance pairing record).
    async fn resolve_target(&self, ticket_ref: &str, run_id: Option<i64>) -> laravel::Result<AgentRunView> {
        let ticket = self
            .tickets
            .find_by_reference(ticket_ref)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {ticket_ref} does not exist")))?;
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

        let run = match run_id {
            Some(run_id) => {
                let run = self
                    .runs
                    .find(run_id)
                    .await?
                    .ok_or_else(|| laravel::abort_with(404, format!("agent run {run_id} does not exist")))?;
                if run.ticket_reference != ticket.reference {
                    return Err(laravel::abort_with(
                        404,
                        format!("agent run {run_id} does not belong to ticket {}", ticket.reference()),
                    ));
                }
                run
            }
            None => self
                .runs
                .for_ticket(ticket_ref)
                .await?
                .into_iter()
                .find(|run| run.role.is_none())
                .ok_or_else(|| {
                    laravel::abort_with(
                        404,
                        format!("ticket {ticket_ref} has no owning run to recover — spawn it first"),
                    )
                })?,
        };
        Ok(run)
    }
}
