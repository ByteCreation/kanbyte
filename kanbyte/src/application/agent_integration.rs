//! Agent integration service (task 4.5; D-part-3a): the R1–R4 slice of
//! agent-integration — owning-agent acceptance (R1), roster spawn with the
//! thinking policy and recorded fallback (R2), per-stage roster naming (R3),
//! and outgoing sub-agent archival with herdr tab closure (R4).
//!
//! The service composes the Phase C repositories ([`AgentRunRepository`],
//! [`SubAgentRepository`]) and drives OpenCode sessions through the domain
//! [`SessionDriver`] port (the real reqwest adapter lives in
//! `src/infra/opencode`; tests pass fakes — the B8 swap pattern). Every event
//! goes through [`EventLogService::record`] (the hub — nothing else writes
//! events here), with the caller's actor channel recorded on each.
//!
//! R6–R8 (heartbeat/sweep/stall-recovery/pause-resume/injection) are
//! D-part-3b and live in [`agent_supervisor`](crate::application::agent_supervisor).
//!
//! Decisions taken in this part (each documented at its method):
//!
//! - The owning agent's acceptance rename is logged as [`EventKind::SubAgentRenamed`]:
//!   it is the only rename event in the log, and the detail distinguishes the
//!   owning session from roster sub-agents.
//! - Acceptance mints the owning [`AgentRun`] (role `None`) — the pairing record
//!   the repository docs expect first for every ticket — and opens the owning
//!   agent's herdr tab, so roster tabs are added "just after" it (R2).
//! - `Stage` → [`RosterKey`] mapping lives with the caller (Phase E): the
//!   domain's `RosterKey` distinguishes the Tasks stage's two roster contexts
//!   (authoring vs executing the task list), which the stage enum alone cannot.
//! - OpenCode session ids were not persisted in D-part-3a; D-part-3b adds the
//!   `agent_runs.opencode_session_id` column (migration 2026_12_20_120012),
//!   and acceptance/roster spawn now store the run's session id so R7 nudges
//!   and R8 injection can target it. R4 archival spans both sides
//!   (add-agent-lifecycle-archive): `archive_outgoing_roster` closes the
//!   herdr tab AND soft-archives the sub-agent's OpenCode session through
//!   [`SessionDriver::archive_session`] — fail-soft (warned, never fails the
//!   stage start). The owning agent's own session is NOT archived here — it
//!   survives every stage transition and archives at the Done close
//!   (`LiveSpawnService::archive_ticket_owning_sessions`).
//! - Single-ticket lifecycle: the ticket's rosters ALL live on the one ticket
//!   (the chain model's predecessor-ticket lookup is gone) — starting a stage
//!   archives the ticket's OUTGOING sub-agents (every live sub-agent whose
//!   role is not the incoming roster's), before the incoming roster lands, so
//!   no two live sessions share a name on the one reference.

use crate::application::event_log::EventLogService;
use crate::domain::{
    Actor, AgentRun, EventKind, Herdr, Roster, RosterKey, SessionDriver, SessionDriverError, SessionId, Stage,
    StandardRoster, ThinkingLevel, owning_session_name,
};
use crate::infra::sqlite::runs::{AgentRunRepository, AgentRunView, NewAgentRun};
use crate::infra::sqlite::sub_agents::{NewSubAgent, SubAgentRepository, SubAgentView};

/// Input for [`AgentIntegrationService::spawn_roster`] (the codebase's `New*`
/// input-struct convention): the stage's roster key, the ticket's stage (the
/// type element of the session names — add-session-naming), the owning agent's
/// session, and whether high thinking is available on this node.
pub struct RosterSpawn<'a> {
    pub ticket_reference: &'a str,
    pub roster_key: RosterKey,
    pub stage: Stage,
    pub owning_session: &'a SessionId,
    pub high_available: bool,
}

/// The agent integration service: owning-agent acceptance, roster spawn,
/// sign-off iteration logging, and outgoing sub-agent archival. State changes go
/// through the Phase C repositories; events go exclusively through
/// [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentIntegrationService {
    runs: AgentRunRepository,
    sub_agents: SubAgentRepository,
    events: EventLogService,
}

impl AgentIntegrationService {
    pub fn new() -> Self {
        Self::default()
    }

    /// R1 — owning-agent acceptance: the owning KanByte agent renames its
    /// OpenCode session to `{ref} KANBYTE` (the domain naming helper — the
    /// ticket's single reference plus the KANBYTE role; the name stays fixed
    /// across every stage of the ticket's life), the owning [`AgentRun`]
    /// (role `None`) is minted as the pairing record, the ticket's herdr
    /// workspace is ensured (created on this FIRST tab-opening spawn, reused
    /// by every later spawn across every stage — the one workspace houses the
    /// ticket's whole life) and the agent's tab opens inside it (roster tabs
    /// follow "just after" it — R2), and the rename is logged as
    /// [`EventKind::SubAgentRenamed`] (the log's only rename kind; the detail
    /// marks it as the owning session) with the caller's actor channel.
    ///
    /// Idempotent: a ticket that already has an owning run returns it unchanged
    /// — a retried acceptance never duplicates the run, the rename, or the
    /// event (the pipeline engine's idempotency doctrine). Ticket existence is
    /// the pipeline's precondition to check; this service pairs runs to
    /// tickets by reference.
    pub async fn accept_ticket<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        session: SessionId,
        ticket_reference: &str,
        actor: Actor,
    ) -> laravel::Result<AgentRunView> {
        if let Some(existing) = self.owning_run(ticket_reference).await? {
            return Ok(existing);
        }

        let session_name = owning_session_name(ticket_reference);
        driver.rename_session(&session, &session_name).await.map_err(|error| {
            laravel::abort_with(
                502,
                format!("owning session rename failed on {ticket_reference}: {error}"),
            )
        })?;

        let run = self
            .runs
            .create(NewAgentRun {
                ticket_reference: ticket_reference.to_string(),
                role: None,
                session_name: session_name.clone(),
                // The owning agent's session id, persisted so R7 nudges and R8
                // injection can target it (D-part-3b migration 120012).
                opencode_session_id: Some(session.as_str().to_string()),
            })
            .await?;
        // The ticket's herdr workspace is ensured BEFORE the owning tab
        // opens: the ticket's FIRST tab-opening spawn creates the workspace
        // labeled with the reference; every later tab-opening spawn — across
        // every stage of the ticket's life — reuses it by label. The one
        // workspace houses the lifetime agent and every stage roster, and
        // closes at Done.
        let workspace = herdr.ensure_workspace(ticket_reference);
        let run = self
            .runs
            .attach_herdr_tab(
                run.db_id,
                herdr.open_tab_in_workspace(workspace, &session_name, session.as_str()),
            )
            .await?;

        self.events
            .record(
                ticket_reference,
                EventKind::SubAgentRenamed,
                actor,
                format!("owning session renamed to \"{session_name}\""),
            )
            .await?;
        Ok(run)
    }

    /// R2/R3 — roster spawn for a stage: spawns one sub-agent per role of
    /// `roster_key` from the standard roster table (R3), each on its own herdr
    /// tab opened just after the owning agent's, named `{ref} {stage} {role
    /// display name}` (single-ticket lifecycle — the ticket's stage is the
    /// title-case element; the old agent-chosen name element dropped out).
    ///
    /// Thinking policy (R2): builders always run on default thinking; reviewers
    /// run on high thinking when `high_available`, otherwise on the best
    /// available level with the fallback recorded on the run AND logged as a
    /// [`EventKind::ThinkingFallbackRecorded`] event. Each spawn logs a
    /// [`EventKind::SubAgentSpawned`] event; sub-agents are persisted in both
    /// `agent_runs` (role + session + session id + herdr tab) and `sub_agents`
    /// (the archival record R4 consumes). Returns the roster's runs in roster
    /// order.
    pub async fn spawn_roster<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        spawn: RosterSpawn<'_>,
        actor: Actor,
    ) -> laravel::Result<Vec<AgentRunView>> {
        let ticket_reference = spawn.ticket_reference;
        let roster_key = spawn.roster_key;
        let stage = spawn.stage;
        let owning_session = spawn.owning_session;
        let high_available = spawn.high_available;
        let roles = StandardRoster::roles_for(roster_key);

        let mut runs = Vec::with_capacity(roles.len());
        for role in roles {
            let session_name = StandardRoster::session_name(ticket_reference, stage, *role);
            let decision = StandardRoster::thinking_for(*role, high_available);

            // Capture the sub-agent's session id: it is persisted on the run so
            // R7 nudges and R8 injection can target it (D-part-3b).
            let sub_session = driver
                .spawn_sub_agent(owning_session, &session_name, decision.level)
                .await
                .map_err(|error| {
                    laravel::abort_with(502, format!("sub-agent spawn failed for {session_name}: {error}"))
                })?;

            let mut run = self
                .runs
                .create(NewAgentRun {
                    ticket_reference: ticket_reference.to_string(),
                    role: Some(*role),
                    session_name: session_name.clone(),
                    opencode_session_id: Some(sub_session.as_str().to_string()),
                })
                .await?;
            if decision.level == ThinkingLevel::High {
                // No fallback: the reviewer simply runs on high (R2 "if available").
                run = self.runs.set_thinking(run.db_id, ThinkingLevel::High).await?;
            }
            if let Some(fallback) = decision.fallback {
                run = self.runs.record_thinking_fallback(run.db_id, fallback).await?;
            }

            self.sub_agents
                .create(NewSubAgent {
                    ticket_reference: ticket_reference.to_string(),
                    role: *role,
                    // The agent-chosen name element dropped out of the session
                    // name (add-session-naming): the sub-agent's identifier —
                    // its role display name — fills the column.
                    name: (*role).display_name().to_string(),
                    session_name: session_name.clone(),
                })
                .await?;

            // Just after the owning agent's tab: roster order preserves the
            // builder-then-reviewer sequence (agent-integration R2). The tab
            // binds THIS sub-agent's session — not the owning one — and lands
            // inside the ticket's workspace (ensure is idempotent per ticket:
            // the owning acceptance already created it, add-herdr-ticket-
            // workspaces D1).
            let workspace = herdr.ensure_workspace(ticket_reference);
            let tab = herdr.open_tab_in_workspace(workspace, &session_name, sub_session.as_str());
            run = self.runs.attach_herdr_tab(run.db_id, tab).await?;

            self.events
                .record(
                    ticket_reference,
                    EventKind::SubAgentSpawned,
                    actor,
                    format!("{session_name} spawned on {:?} thinking", decision.level),
                )
                .await?;
            if let Some(fallback) = decision.fallback {
                self.events
                    .record(
                        ticket_reference,
                        EventKind::ThinkingFallbackRecorded,
                        actor,
                        format!(
                            "{session_name}: {:?} thinking unavailable, fell back to {:?}",
                            fallback.requested, fallback.actual
                        ),
                    )
                    .await?;
            }
            runs.push(run);
        }
        Ok(runs)
    }

    /// R2 — records one reviewer sign-off iteration on the reviewer run and
    /// logs a [`EventKind::ReviewerSignoffIteration`] event: stages iterate
    /// between builder and reviewer until the reviewer signs off, and every
    /// iteration is logged. Refused on a non-reviewer run (422): sign-off is
    /// the reviewer's act.
    pub async fn record_signoff_iteration(&self, run_db_id: i64, actor: Actor) -> laravel::Result<AgentRunView> {
        let run = self
            .runs
            .find(run_db_id)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("agent run {run_db_id} does not exist")))?;
        if !run.role().is_some_and(|role| role.is_reviewer()) {
            return Err(laravel::abort_with(
                422,
                format!(
                    "{} is not a reviewer run — sign-off iterations belong to the reviewer",
                    run.session_name()
                ),
            ));
        }

        let run = self.runs.record_signoff_iteration(run_db_id).await?;
        self.events
            .record(
                &run.ticket_reference,
                EventKind::ReviewerSignoffIteration,
                actor,
                format!("{} sign-off iteration {}", run.session_name(), run.signoff_iterations()),
            )
            .await?;
        Ok(run)
    }

    /// R4 — starting a stage archives the ticket's OUTGOING sub-agents: every
    /// live sub-agent on the ticket whose role is NOT in `incoming` — the
    /// incoming roster's members survive — archives through the R4 mechanism:
    /// herdr session archived + tab closed, run herdr tab cleared,
    /// `sub_agents.archived_at` stamped, and the sub-agent's OpenCode session
    /// soft-archived through the documented OpenAPI (add-agent-lifecycle-
    /// archive: `PATCH /api/session/{id}` with `archived: true` via
    /// [`SessionDriver::archive_session`]) — with one [`EventKind::SubAgentArchived`]
    /// event per sub-agent on the ticket's History (`event_detail` tailors the
    /// line). The owning agent's tab and runs survive (only sub-agents are
    /// archived; the lifetime session archives at the Done close instead —
    /// [`LiveSpawnService::archive_ticket_owning_sessions`](crate::application::live_spawn::LiveSpawnService::archive_ticket_owning_sessions)).
    ///
    /// Single-ticket lifecycle: the ticket's rosters ALL live on the one
    /// ticket (the chain model's predecessor-ticket lookup is gone), so this
    /// single pass is the roster-context boundary — the previous stage's
    /// roster, the authoring pair under an incoming execute roster, and a
    /// rework's stale rosters all archive by the same rule, before the
    /// incoming roster lands (no two live sessions share a name on the one
    /// reference).
    ///
    /// Idempotent: already-archived sub-agents are skipped, so a retried stage
    /// start never duplicates archival, driver calls, or events. Fail-soft on
    /// the OpenCode side: a driver failure is warned and never fails the
    /// committed stage start — the KanByte-side archival stands.
    pub async fn archive_outgoing_roster<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_reference: &str,
        incoming: RosterKey,
        event_detail: &str,
        actor: Actor,
    ) -> laravel::Result<usize> {
        let incoming_roles = StandardRoster::roles_for(incoming);
        let mut archived = 0;
        for sub_agent in self.sub_agents.live_for_ticket(ticket_reference).await? {
            if !incoming_roles.contains(&sub_agent.role) {
                self.archive_live_sub_agent(driver, herdr, &sub_agent, event_detail, actor)
                    .await?;
                archived += 1;
            }
        }
        Ok(archived)
    }

    /// Done-close sub-agent archival (single-ticket lifecycle): EVERY live
    /// sub-agent on the ticket — the final stage's roster included (stage
    /// advance archives the OUTGOING roster, never the stage's own) —
    /// archives through the same R4 mechanism as stage advance: herdr tab
    /// closed + handle cleared + OpenCode session soft-archived + local mark +
    /// [`EventKind::SubAgentArchived`] event, with the transition's actor.
    ///
    /// Idempotent: `live_for_ticket` skips already-archived sub-agents, so a
    /// retried Done close never duplicates the archival, the driver calls, or
    /// the events. Fail-soft PER SESSION on the OpenCode side: a driver
    /// failure is warned and the KanByte-side archival stands.
    pub async fn archive_ticket_sub_agents<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_reference: &str,
        actor: Actor,
    ) -> laravel::Result<usize> {
        let mut archived = 0;
        for sub_agent in self.sub_agents.live_for_ticket(ticket_reference).await? {
            self.archive_live_sub_agent(driver, herdr, &sub_agent, "archived at Done close", actor)
                .await?;
            archived += 1;
        }
        Ok(archived)
    }

    /// Archive ONE live sub-agent through the R4 mechanism — extracted so
    /// chain close reuses the stage-advance archival verbatim
    /// (align-agent-lifecycle D3.1): herdr-side session archival (the
    /// stateless label close catches tabs an earlier instance opened) + the
    /// run's tab closed with its handle cleared, the OpenCode session
    /// soft-archive (fail-soft — a driver failure is warned, the KanByte-side
    /// archival stands), the local archived mark, and the
    /// [`EventKind::SubAgentArchived`] event on the sub-agent's ticket
    /// History (`event_detail` tailors the line: stage advance vs chain
    /// close vs roster swap).
    async fn archive_live_sub_agent<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        sub_agent: &SubAgentView,
        event_detail: &str,
        actor: Actor,
    ) -> laravel::Result<()> {
        herdr.archive_session(&sub_agent.session_name);

        // Clear the sub-agent run's herdr tab with it (R4); the run's
        // session name pairs it to the sub-agent row. Under the single-ticket
        // lifecycle a rework RESPAWN reuses the roster's session name on the
        // same reference, so the pairing must resolve to THIS (live) sub-
        // agent's own run, not merely any run carrying the name. Runs come
        // back in spawn order and — the liveness-aware guard admits at most
        // one live sub-agent per session name, and every earlier same-name
        // run belongs to an already-archived sub-agent — the live sub-agent's
        // run is the LAST one with that name.
        let run = self
            .runs
            .for_ticket(&sub_agent.ticket_reference)
            .await?
            .into_iter()
            .rfind(|run| run.session_name() == sub_agent.session_name);
        if let Some(run) = run {
            if let Some(tab) = run.herdr_tab() {
                herdr.close_tab(tab);
            }
            self.runs.clear_herdr_tab(run.db_id).await?;

            // The OpenCode side of the archival (add-agent-lifecycle-
            // archive): the sub-agent's session soft-archives on the
            // server too, through the documented OpenAPI — never a
            // hard delete. Fail-soft (D4): a driver failure is warned
            // and the KanByte-side archival stands.
            let session_id = run.opencode_session_id.as_deref();
            if let Err(error) = archive_sub_agent_session(driver, session_id).await {
                tracing::warn!(
                    ticket = %sub_agent.ticket_reference,
                    session = session_id.unwrap_or_default(),
                    "OpenCode sub-agent session archive failed — the KanByte-side archival stands: {error}"
                );
            }
        }

        self.sub_agents.mark_archived(sub_agent.db_id).await?;
        self.events
            .record(
                &sub_agent.ticket_reference,
                EventKind::SubAgentArchived,
                actor,
                format!("{} {event_detail}", sub_agent.session_name),
            )
            .await?;
        Ok(())
    }

    /// The ticket's owning agent run (role `None`) — the acceptance pairing
    /// record; `None` before the owning agent accepts.
    async fn owning_run(&self, ticket_reference: &str) -> laravel::Result<Option<AgentRunView>> {
        Ok(self
            .runs
            .for_ticket(ticket_reference)
            .await?
            .into_iter()
            .find(|run| run.role().is_none()))
    }
}

/// The OpenCode side of the R4 archival (add-agent-lifecycle-archive): the
/// sub-agent's session soft-archives on the server too, through the
/// documented OpenAPI (`PATCH /api/session/{id}` with `archived: true`) —
/// never a hard delete. A run without a session id (pre-D-part-3b) is a
/// no-op: nothing to archive, no speculative call.
async fn archive_sub_agent_session<D: SessionDriver>(
    driver: &mut D,
    session_id: Option<&str>,
) -> Result<(), SessionDriverError> {
    match session_id {
        Some(session_id) => driver.archive_session(&SessionId::new(session_id)).await,
        None => Ok(()),
    }
}
