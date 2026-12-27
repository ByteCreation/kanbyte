//! Live stage-execution spawn (add-live-agent-spawn; L1–L7; single-ticket
//! lifecycle): the production trigger the agent-integration service layer was
//! built for — pressing Go AFTER `start_execution` commits (ticket In-progress
//! with `StageTriggered`) resolves the ticket's LIFETIME owning agent
//! (`{ref} KANBYTE` — created on first need, fixed across every stage),
//! archives the ticket's OUTGOING sub-agents (R4 — every live sub-agent whose
//! role is not the incoming roster's), spawns the stage's roster (R2/R3) into
//! the ticket's ONE herdr workspace, and delivers the stage's prompt (the
//! project-committed file over the embedded stock — add-stage-prompt-files;
//! R5) to the lifetime session behind a connection header (L6) so the
//! agent can work the ticket through the API.
//!
//! Gated by the `live_spawn` setting (add-settings-page task 3.3: resolved
//! per use through [`SettingsService`] — db override → env → default, so the
//! `KANBYTE_LIVE_SPAWN` gate flips live without a restart; default off — L5:
//! a spawned agent is real LLM work on this node, so tests stay hermetic and
//! the cost explicit). Same per-use resolution for the roster's high-thinking
//! availability, the adapter's endpoint/model pinning, the herdr binary, and
//! the connection header's API base.
//! Spawn is attempted only when the ticket's TARGET roster (its stage's Go
//! roster) has no LIVE run yet (L4, roster-context keyed AND liveness-aware —
//! audit H3: archived runs never block a respawn, so a stepped-back ticket's
//! rework Go respawns its roster instead of no-oping; `accept_ticket`'s own
//! idempotency is the second line). Fail-soft by contract (L7): any adapter failure is
//! audited as an [`EventKind::AgentSpawnFailed`] event on the ticket +
//! `tracing::warn` — the Go request never fails (the transition already
//! committed; [`delivery`](crate::application::delivery) is the precedent).
//!
//! The terminal lifecycle's archive half (add-agent-lifecycle-archive;
//! single-ticket lifecycle): at the Done transition (`PipelineEngine::
//! record_test_outcome` Advance — the only Done site),
//! `archive_ticket_owning_sessions_with` closes EVERY live agent of the
//! ticket — every stage roster (tab closed + handle cleared + session
//! soft-archived, the final stage's included), the lifetime owning agent (tab,
//! handle, and session), and the ticket's herdr workspace after the tabs are
//! gone — idempotent, fail-soft per item, warned.
//!
//! Decisions taken here (each documented at its step):
//!
//! - Stage → [`RosterKey`] mapping (L3, the agent-integration R3 table):
//!   Tasks → `ExecuteTasks`, Review → `ExecuteReview`, Test → `ExecuteTest`
//!   (Go on a Tasks ticket EXECUTES it — the execute pair is the
//!   `ExecuteTasks` key's trigger point; the ticket's AUTHORING roster spawns
//!   at the create-tasks trigger instead, and the outgoing authoring pair
//!   archives as the execute roster lands — the outgoing-roster pass covers
//!   it). The generation-gated stages (Brief/Spec) have no Go trigger and are
//!   not wired.
//! - Work routing (task 4.4, owner directive): each stage's specialist work is
//!   briefed to its designated specialist — spec authoring → SPEC-WRITER,
//!   execution → the execute roster's specialist (`TASK-EXECUTOR` for the
//!   Tasks execute stage); the lifetime agent owns/coordinates AND authors the
//!   opening Brief (reviewed by BRIEF-REVIEWER). The wiring: the Go trigger
//!   delivers the prompt keyed to the stage the executed work
//!   PRODUCES — the Flow.drawio lane whose cell describes that work (lane 4
//!   executes the Tasks ticket and generates the Review ticket, and so on;
//!   see [`execution_prompt_stage`]) — so Go on Tasks delivers the
//!   TASK-EXECUTOR execution brief, Go on Review the REVIEWER-BUILDER brief,
//!   Go on Test the TEST-BUILDER brief. The prompt reaches the LIFETIME
//!   session, which briefs the roster specialist per its content; the
//!   generation triggers (green light / create-spec / create-tasks) deliver
//!   their own stage's prompt unchanged.
//! - Session naming (single-ticket lifecycle): every session is named from
//!   the ticket's one reference — the lifetime owning session `{ref} KANBYTE`
//!   (fixed at acceptance, no per-stage churn) and roster sessions
//!   `{ref} {stage} {role display name}` (deterministic by construction;
//!   reproducibility over charm).
//! - The connection header embeds the API base (`KANBYTE_API_BASE`), the
//!   seed token (`KANBYTE_SEED_TOKEN`, env-only per N2) when set, and the
//!   heartbeat guidance for the runs the spawn minted (owning run id +
//!   endpoint, roster run ids — review finding round 2: the supervisor
//!   marks silent runs stalled, so the agent must be told how to keep them
//!   alive). Unset token: the header ships without the auth line and the
//!   inability to authenticate is warned. Per-run scoped-token minting is a
//!   recorded follow-up.

use crate::application::agent_integration::{AgentIntegrationService, RosterSpawn};
use crate::application::event_log::EventLogService;
use crate::application::settings::SettingsService;
use crate::application::stage_prompts;
use crate::config::services::KanbyteAuth;
use crate::domain::{
    Actor, AgentRepository, AgentRun, EventKind, Herdr, Roster, RosterKey, RunStatus, SessionDriver, SessionId, Stage,
    StandardRoster, owning_session_name,
};
use crate::infra::herdr::RealHerdr;
use crate::infra::opencode::OpenCodeAdapter;
use crate::infra::sqlite::agent_registry::SqliteAgentRepository;
use crate::infra::sqlite::runs::{AgentRunRepository, AgentRunView};
use crate::infra::sqlite::sub_agents::SubAgentRepository;
use crate::infra::sqlite::tickets::TicketRepository;

/// The live-spawn service: the Go trigger's fail-soft entry point over the
/// generic [`spawn_for_stage_with`](Self::spawn_for_stage_with) core. State
/// changes go through the [`AgentIntegrationService`] and the Phase C
/// repositories; the spawn failure audit goes through [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveSpawnService {
    runs: AgentRunRepository,
    sub_agents: SubAgentRepository,
    events: EventLogService,
    integration: AgentIntegrationService,
    tickets: TicketRepository,
}

impl LiveSpawnService {
    pub fn new() -> Self {
        Self::default()
    }

    /// The L2 spawn sequence, generic over the session driver (the B8 swap
    /// pattern), RETARGETED to the ticket's LIFETIME agent (align-agent-
    /// lifecycle D1; single-ticket lifecycle): resolve (or lazily ensure) the
    /// ticket's LIFETIME owning agent on the ticket itself — no fresh owning
    /// session per stage — then archive the ticket's OUTGOING sub-agents (R4:
    /// every live sub-agent whose role is not the incoming roster's — the
    /// previous stage's roster, the authoring pair under an execute roster, a
    /// rework's stale rosters, all by the same rule), spawn the stage's roster
    /// parented by the lifetime session into the ticket's ONE workspace
    /// (R2/R3), and deliver the executed work's prompt (R5/L6; task
    /// 4.4 work routing — keyed to the stage the work produces, see
    /// [`execution_prompt_stage`]) to the LIFETIME session behind the
    /// connection header. The caller owns
    /// the flag check and the idempotency guard ([`LiveSpawnService::try_spawn`]).
    ///
    /// The herdr port carries `+ Send` because the Go handler's future must
    /// be `Send` (the framework's handler bound); every adapter — real or
    /// fake — is `Send`.
    pub async fn spawn_for_stage_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        actor: Actor,
    ) -> laravel::Result<()> {
        let ticket = self
            .tickets
            .find_by_reference(ticket_ref)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {ticket_ref} does not exist")))?;
        let roster_key = roster_key_for(ticket.stage).ok_or_else(|| {
            laravel::abort_with(
                422,
                format!(
                    "stage {:?} has no live-spawn roster — Go only spawns Tasks/Review/Test",
                    ticket.stage
                ),
            )
        })?;

        // 1. The ticket's LIFETIME owning agent (align-agent-lifecycle D1):
        //    resolved on the ticket itself, lazily ensured when the ticket has
        //    none (pre-change tickets, gate-off history). It survives EVERY
        //    stage transition — only the Done close archives it.
        let (owning_run, session) = self
            .resolve_or_ensure_lifetime(driver, herdr, ticket_ref, actor)
            .await?;

        // 2. R4 — the outgoing roster archives BEFORE the incoming one lands
        //    (task 4.3: no two live sessions share a name on the one ref):
        //    every live sub-agent whose role is not the incoming roster's —
        //    herdr tabs AND OpenCode sessions (add-agent-lifecycle-archive).
        //    A failed incoming spawn (L7 fail-soft) after the archival is
        //    recoverable: the liveness-aware guard sees no live incoming runs,
        //    so the next Go respawns the roster.
        self.integration
            .archive_outgoing_roster(
                driver,
                herdr,
                ticket_ref,
                roster_key,
                "archived on stage advance",
                actor,
            )
            .await?;

        // 3. R2/R3 — the stage roster, parented by the LIFETIME session and
        //    landing in the ticket's ONE workspace. The session names are
        //    deterministic by construction (`{ref} {stage} {role}` —
        //    single-ticket lifecycle), so a retried spawn reuses the same
        //    names; the L4 guard keeps a retried Go from re-spawning. The
        //    roster run ids join the header (the supervisor tracks them too).
        //    The high-thinking availability resolves per use (task 3.3).
        let roster_runs = self
            .spawn_stage_roster(driver, herdr, ticket_ref, roster_key, &session, actor)
            .await?;
        let roster_run_ids: Vec<i64> = roster_runs.iter().map(|run| run.db_id).collect();

        // 4. The executed work's prompt, behind the connection
        //    header — delivered to the LIFETIME session, which briefs the
        //    execute roster's specialist per the prompt's routing (task 4.4:
        //    the prompt is keyed to the stage the work PRODUCES — the
        //    Flow.drawio lane whose cell describes it). The header carries the
        //    LIFETIME run's id for the heartbeat guidance (D1).
        self.deliver_stage_prompt(
            driver,
            &session,
            owning_run.db_id,
            ticket_ref,
            execution_prompt_stage(ticket.stage),
            &roster_run_ids,
        )
        .await?;
        Ok(())
    }

    /// The Go-trigger entry point (L1/L5/L7): gated by `KANBYTE_LIVE_SPAWN`,
    /// idempotent on the TARGET roster's existing runs (L4, roster-context
    /// keyed — close-e2e-flow-divergences D2), fail-soft by contract — a spawn
    /// failure is audited as [`EventKind::AgentSpawnFailed`] on the ticket
    /// and warned, never propagated (the transition already committed).
    pub async fn try_spawn(&self, ticket_ref: &str, actor: Actor) -> laravel::Result<()> {
        // L5 — off (the default), Go stays state machine + event only. The
        // gate resolves per use (task 3.3): a db override flips it live.
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }

        // L4 — the guard, roster-context keyed AND liveness-aware (audit H3):
        // skip only when the TARGET roster (the stage's Go roster) already has
        // a LIVE run on the ticket. A retried `go` for the same roster stays a
        // no-op; a DIFFERENT roster context on the ticket (the ticket's
        // authoring pair, carrying runs from create-tasks) does not block the
        // Go roster; and ARCHIVED runs never block a respawn — a ticket that
        // stepped back to a stage it previously ran (rework) respawns that
        // stage's roster instead of no-oping. Kept off the LIFETIME run: it
        // carries no sub-agent row, so the guard never sees it (align-agent-
        // lifecycle idempotency note).
        if self.target_roster_spawned(ticket_ref).await? {
            return Ok(());
        }

        // The Go trigger's stage: the ticket's CURRENT stage (Go on a stage
        // EXECUTES it — the triggered stage the spawn path resolves the
        // stage-model tier against). A missing ticket reads no stage: the
        // tier falls through and spawn_for_stage_with 404s as before (the
        // fail-soft flow is unchanged).
        let stage = match self.tickets.find_by_reference(ticket_ref).await {
            Ok(ticket) => ticket.map(|ticket| ticket.stage),
            Err(error) => {
                tracing::warn!(
                    ticket = ticket_ref,
                    "ticket lookup failed during spawn — the stage-model tier falls through: {error}"
                );
                None
            }
        };
        // The adapters take their resolved settings (task 3.3).
        let (mut driver, mut herdr) = self.build_adapters(&settings, ticket_ref, stage).await?;
        if let Err(error) = self
            .spawn_for_stage_with(&mut driver, &mut herdr, ticket_ref, actor)
            .await
        {
            // L7 — the failure is audited on the ticket, never propagated.
            tracing::warn!(
                ticket = ticket_ref,
                "live agent spawn failed — the transition stands: {error}"
            );
            self.record_spawn_failure(ticket_ref, actor, &error).await;
        }
        Ok(())
    }

    /// The brief-creation spawn (align-agent-lifecycle D1/D2): the ticket's
    /// LIFETIME owning agent + the BRIEF roster (BRIEF-REVIEWER, auto-review at
    /// brief generation), spawned alongside each other — NO prompt (the brief is
    /// not green-lit yet; the green-light trigger delivers it). Gated by
    /// `live_spawn` (cost stays explicit; off = state machine only, exactly
    /// today's behavior), idempotent per ticket, fail-soft by contract. The
    /// lifetime run and the BRIEF roster land on the ticket itself — the one
    /// ticket's whole life lives here.
    pub async fn try_spawn_for_brief(&self, brief_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        // Idempotent per ticket: the first brief spawn finds no runs on the
        // ticket; a retried spawn finds the lifetime run + the BRIEF roster
        // and skips (the ticket's runs accumulate across its stages, so the
        // guard stays "any run at all" — only the creation moment is empty).
        if !self.runs.for_ticket(brief_ref).await?.is_empty() {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, brief_ref, Some(Stage::Brief)).await?;
        if let Err(error) = self
            .spawn_at_brief_with(&mut driver, &mut herdr, brief_ref, actor)
            .await
        {
            tracing::warn!(
                ticket = brief_ref,
                "brief-time live agent spawn failed — the transition stands: {error}"
            );
            self.record_spawn_failure(brief_ref, actor, &error).await;
        }
        Ok(())
    }

    /// The create-spec trigger (align-agent-lifecycle D1/D2): resolve/ensure the
    /// lifetime agent, archive the ticket's OUTGOING roster (BRIEF-REVIEWER —
    /// the spec trigger swaps rosters), spawn the SPEC roster in the ticket's
    /// ONE workspace, and deliver the SPEC stage prompt to the
    /// lifetime session. Gated + fail-soft, idempotent on the SPEC roster's
    /// liveness (the ticket's runs accumulate across its stages, so the guard
    /// is roster-context keyed, not "any run at all").
    pub async fn try_spawn_for_spec(&self, spec_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        if self.roster_live(spec_ref, RosterKey::Spec).await? {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, spec_ref, Some(Stage::Spec)).await?;
        if let Err(error) = self
            .spawn_roster_at_trigger_with(&mut driver, &mut herdr, spec_ref, RosterKey::Spec, Stage::Spec, actor)
            .await
        {
            tracing::warn!(
                ticket = spec_ref,
                "create-spec live agent spawn failed — the transition stands: {error}"
            );
            self.record_spawn_failure(spec_ref, actor, &error).await;
        }
        Ok(())
    }

    /// The create-tasks trigger (align-agent-lifecycle D1/D2): the tasks
    /// AUTHORING roster (TASK-BUILDER / TASK-REVIEWER — `RosterKey::Tasks`),
    /// spawned in the ticket's ONE workspace, with the TASKS stage
    /// prompt delivered to the lifetime session. (Go on the same ticket later
    /// spawns the EXECUTE roster — `RosterKey::ExecuteTasks` — the ticket's
    /// second roster context; the outgoing authoring pair archives as it
    /// lands.) Gated + fail-soft, idempotent on the authoring roster's
    /// liveness.
    pub async fn try_spawn_for_tasks(&self, tasks_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        if self.roster_live(tasks_ref, RosterKey::Tasks).await? {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, tasks_ref, Some(Stage::Tasks)).await?;
        if let Err(error) = self
            .spawn_roster_at_trigger_with(
                &mut driver,
                &mut herdr,
                tasks_ref,
                RosterKey::Tasks,
                Stage::Tasks,
                actor,
            )
            .await
        {
            tracing::warn!(
                ticket = tasks_ref,
                "create-tasks live agent spawn failed — the transition stands: {error}"
            );
            self.record_spawn_failure(tasks_ref, actor, &error).await;
        }
        Ok(())
    }

    /// The green-light trigger (align-agent-lifecycle D1): deliver the
    /// BRIEF stage prompt to the lifetime session ("it's over to the agent to
    /// generate KanByte actions"). No roster spawns (the BRIEF roster already
    /// landed at brief creation). Gated + fail-soft; the lifetime agent is
    /// lazily ensured when the ticket has none (gate-off history).
    pub async fn try_prompt_after_green_light(&self, brief_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, brief_ref, Some(Stage::Brief)).await?;
        if let Err(error) = self
            .prompt_after_green_light_with(&mut driver, &mut herdr, brief_ref, actor)
            .await
        {
            tracing::warn!(
                ticket = brief_ref,
                "green-light prompt delivery failed — the transition stands: {error}"
            );
            self.record_spawn_failure(brief_ref, actor, &error).await;
        }
        Ok(())
    }

    /// Build the spawn adapters from the resolved settings (task 3.3): the
    /// OpenCode driver (endpoint + model pin through the F2-A chain — the
    /// stage's selected model, then the ticket's assigned agent's pin, then
    /// the default assigned agent's pin, then the global `opencode_model`,
    /// then the server default) and the herdr adapter (bin).
    async fn build_adapters(
        &self,
        settings: &SettingsService,
        audit_ref: &str,
        stage: Option<Stage>,
    ) -> laravel::Result<(OpenCodeAdapter, RealHerdr)> {
        let model = self.model_pin_chain(settings, audit_ref, stage).await?;
        let driver = OpenCodeAdapter::from_resolved(settings.opencode_api_url().await?, model);
        let herdr = RealHerdr::new(settings.herdr_bin().await?);
        Ok((driver, herdr))
    }

    /// The ticket's owning agent run (role `None`) — the acceptance pairing
    /// record — or `None` before the owning agent accepts.
    async fn owning_run_on(&self, reference: &str) -> laravel::Result<Option<AgentRunView>> {
        Ok(self
            .runs
            .for_ticket(reference)
            .await?
            .into_iter()
            .find(|run| run.role.is_none()))
    }

    /// L4 guard resolution (liveness-aware, audit H3): has the ticket's
    /// TARGET roster — its stage's Go roster (`roster_key_for`) — already
    /// spawned LIVE? A missing ticket or a stage without a Go roster answers
    /// false: the spawn path 404/422s fail-soft with the same audit shape.
    async fn target_roster_spawned(&self, ticket_ref: &str) -> laravel::Result<bool> {
        let Some(ticket) = self.tickets.find_by_reference(ticket_ref).await? else {
            return Ok(false);
        };
        let Some(roster_key) = roster_key_for(ticket.stage) else {
            return Ok(false);
        };
        self.roster_live(ticket_ref, roster_key).await
    }

    /// Liveness check (audit H3): does `roster_key` have a LIVE (non-archived)
    /// sub-agent on the ticket? Archived runs never block a respawn — a ticket
    /// that stepped back to a stage it previously ran (rework) respawns that
    /// stage's roster instead of no-oping on its archived runs. Keyed on the
    /// `sub_agents` record (the archival mark lives there — `mark_archived`),
    /// so a retired roster's rows never count.
    async fn roster_live(&self, ticket_ref: &str, roster_key: RosterKey) -> laravel::Result<bool> {
        let roles = StandardRoster::roles_for(roster_key);
        Ok(self
            .sub_agents
            .live_for_ticket(ticket_ref)
            .await?
            .into_iter()
            .any(|sub_agent| roles.contains(&sub_agent.role)))
    }

    /// Resolve the ticket's LIFETIME owning agent (align-agent-lifecycle D1;
    /// single-ticket lifecycle): the owning run (role `None`) on the ticket
    /// itself — the one that survives every stage transition — or, when the
    /// ticket has none (pre-change tickets, gate-off history), lazily ensure
    /// one through the same gated/fail-soft path: create the owning OpenCode
    /// session (`{ref} KANBYTE` — fixed at acceptance) and accept it on the
    /// ticket reference. Returns the lifetime run + its session.
    async fn resolve_or_ensure_lifetime<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        actor: Actor,
    ) -> laravel::Result<(AgentRunView, SessionId)> {
        if let Some(run) = self.owning_run_on(ticket_ref).await? {
            let session_id = run.opencode_session_id.clone().ok_or_else(|| {
                laravel::abort_with(
                    502,
                    format!("the lifetime run for {ticket_ref} carries no OpenCode session"),
                )
            })?;
            return Ok((run, SessionId::new(session_id)));
        }
        // Lazily ensure — the brief-time spawn's shape, reached lazily for a
        // ticket created before the gate (or before this change). The ticket
        // must exist: a lazy ensure on a missing ticket is a 404, never a
        // dangling owning run.
        self.tickets
            .find_by_reference(ticket_ref)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {ticket_ref} does not exist")))?;
        let session = driver
            .create_session(&owning_session_name(ticket_ref))
            .await
            .map_err(|error| {
                laravel::abort_with(
                    502,
                    format!("lifetime session creation failed for {ticket_ref}: {error}"),
                )
            })?;
        let run = self
            .integration
            .accept_ticket(driver, herdr, session.clone(), ticket_ref, actor)
            .await?;
        Ok((run, session))
    }

    /// Spawn a stage's roster (R2/R3): one sub-agent per role of `roster_key`,
    /// parented by `owning_session`, each on its own herdr tab inside the
    /// ticket's ONE workspace. The ticket's stage (read from the ticket itself)
    /// is the stage element of the session names (`{ref} {stage} {role}`).
    /// Returns the roster's runs in roster order.
    async fn spawn_stage_roster<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        roster_key: RosterKey,
        owning_session: &SessionId,
        actor: Actor,
    ) -> laravel::Result<Vec<AgentRunView>> {
        let ticket = self
            .tickets
            .find_by_reference(ticket_ref)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {ticket_ref} does not exist")))?;
        let settings = SettingsService::new();
        self.integration
            .spawn_roster(
                driver,
                herdr,
                RosterSpawn {
                    ticket_reference: ticket_ref,
                    roster_key,
                    stage: ticket.stage,
                    owning_session,
                    high_available: settings.high_thinking().await?,
                },
                actor,
            )
            .await
    }

    /// Deliver a stage's prompt behind the connection header (R5/L6) to
    /// `session`, resolved from the project's prompt files (project-committed
    /// file over embedded stock — add-stage-prompt-files; resolution can never
    /// fail with an unseeded store: the stock always resolves). The header
    /// carries the LIFETIME run's id for the heartbeat guidance (D1). The
    /// delivered content carries the `{ticket_ref}` prompt variable
    /// substituted; the other variables stay literal (see below).
    async fn deliver_stage_prompt<D: SessionDriver>(
        &self,
        driver: &mut D,
        session: &SessionId,
        owning_run_id: i64,
        ticket_ref: &str,
        stage: Stage,
        roster_run_ids: &[i64],
    ) -> laravel::Result<()> {
        let prompt = stage_prompts::resolve(stage).await?;
        // Prompt variables (refine-settings-ux-and-prompt-variables item 1):
        // the delivery-known `{ticket_ref}` substitutes into the RESOLVED
        // content — project file or stock alike, so custom prompts get the
        // mechanism too. `{todo_id}` (runtime — the todo is created DURING the
        // stage, unknown here), `{ROLE}` (roster-naming context), and unknown
        // `{tokens}` stay literal BY DESIGN. DELIVERY-side only: the editors
        // and GET /api/prompts keep serving the raw template.
        let content = prompt.content.replace("{ticket_ref}", ticket_ref);
        // The API base + project docroot resolve per use (task 3.3 — a kanbyte.env
        // file entry reaches the next trigger's header without a restart;
        // add-file-driven-config D7); the seed token stays a config-tier read
        // (env-only per N2, not a settings item).
        let settings = SettingsService::new();
        let api_base = settings.kanbyte_api_base().await?;
        let project_dir = settings.project_dir().await?;
        let seed_token = laravel::config()
            .section::<KanbyteAuth>()
            .seed_token
            .clone()
            .filter(|token| !token.trim().is_empty());
        let header = connection_header(
            ticket_ref,
            owning_run_id,
            roster_run_ids,
            &api_base,
            seed_token,
            project_dir.as_deref(),
        );
        driver
            .send_prompt(session, &format!("{header}{content}"))
            .await
            .map_err(|error| laravel::abort_with(502, format!("prompt delivery failed for {ticket_ref}: {error}")))?;
        Ok(())
    }

    /// The brief-creation core (generic over the driver): the lifetime owning
    /// agent on the ticket + the BRIEF roster (BRIEF-REVIEWER), no
    /// prompt (the brief is not green-lit yet).
    pub async fn spawn_at_brief_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        brief_ref: &str,
        actor: Actor,
    ) -> laravel::Result<()> {
        let (_owning_run, session) = self.resolve_or_ensure_lifetime(driver, herdr, brief_ref, actor).await?;
        self.spawn_stage_roster(driver, herdr, brief_ref, RosterKey::Brief, &session, actor)
            .await?;
        Ok(())
    }

    /// The create-spec / create-tasks stage-trigger core (generic over the
    /// driver): resolve/ensure the lifetime agent, archive the ticket's
    /// OUTGOING sub-agents (R4 — every live sub-agent whose role is not the
    /// incoming roster's; the mechanism is unchanged, more stages feed it),
    /// spawn this trigger's roster in the ticket's ONE workspace (the roster's
    /// session names carry the ticket's own stage — single-ticket lifecycle),
    /// and deliver the stage prompt to the lifetime session.
    pub async fn spawn_roster_at_trigger_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        roster_key: RosterKey,
        prompt_stage: Stage,
        actor: Actor,
    ) -> laravel::Result<()> {
        let (owning_run, session) = self
            .resolve_or_ensure_lifetime(driver, herdr, ticket_ref, actor)
            .await?;
        // R4 — the outgoing roster archives BEFORE the incoming one lands
        // (task 4.3: no two live sessions share a name on the one ref).
        self.integration
            .archive_outgoing_roster(
                driver,
                herdr,
                ticket_ref,
                roster_key,
                "archived on stage advance",
                actor,
            )
            .await?;
        let roster_runs = self
            .spawn_stage_roster(driver, herdr, ticket_ref, roster_key, &session, actor)
            .await?;
        let roster_run_ids: Vec<i64> = roster_runs.iter().map(|run| run.db_id).collect();
        self.deliver_stage_prompt(
            driver,
            &session,
            owning_run.db_id,
            ticket_ref,
            prompt_stage,
            &roster_run_ids,
        )
        .await?;
        Ok(())
    }

    /// The green-light core (generic over the driver): resolve/ensure the
    /// lifetime agent and deliver the BRIEF stage prompt — no roster.
    pub async fn prompt_after_green_light_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        brief_ref: &str,
        actor: Actor,
    ) -> laravel::Result<()> {
        let (owning_run, session) = self.resolve_or_ensure_lifetime(driver, herdr, brief_ref, actor).await?;
        self.deliver_stage_prompt(driver, &session, owning_run.db_id, brief_ref, Stage::Brief, &[])
            .await?;
        Ok(())
    }

    /// L7 — the fail-soft audit: the failure joins the ticket's History; a
    /// failure to record it is itself warned, never propagated.
    async fn record_spawn_failure(&self, ticket_ref: &str, actor: Actor, error: &laravel::Error) {
        let detail = format!("live spawn failed: {error}");
        if let Err(record_error) = self
            .events
            .record(ticket_ref, EventKind::AgentSpawnFailed, actor, detail)
            .await
        {
            tracing::warn!(
                ticket = ticket_ref,
                "the failed spawn could not be audited: {record_error}"
            );
        }
    }

    /// D3 + F2-A — the full model-pin chain: the STAGE's selected model (the
    /// F1-A frontmatter `model:` key on the stage's prompt file — the owner's
    /// absolute precedence: when set, it WINS over every other tier) → the
    /// ticket's ASSIGNED agent's pin → the `agent.default_assigned` agent's
    /// pin → the global `opencode_model` setting → the server default (`None`).
    /// The stage tier and the two agent tiers are fail-soft inside (a
    /// resolution failure warns and falls through; an assignment naming a
    /// removed agent degrades to the documented fallback — no FK); the global
    /// tier keeps its existing error behavior (the caller's `?` propagates it
    /// — unchanged). `stage: None` (the ticket's stage unknown — a missing
    /// ticket) skips the stage tier; the chain is then exactly the pre-change
    /// one. Exposed so the tier tests drive the chain directly; `try_spawn`,
    /// `restart_session`, and the Done-close archival all resolve through it.
    pub async fn resolve_model_pin(&self, ticket_ref: &str, stage: Option<Stage>) -> laravel::Result<Option<String>> {
        let settings = SettingsService::new();
        self.model_pin_chain(&settings, ticket_ref, stage).await
    }

    /// The chain's single implementation (the spawn adapters, the public
    /// [`resolve_model_pin`](Self::resolve_model_pin), and the Done-close
    /// archival all resolve through it — one chain, every site).
    async fn model_pin_chain(
        &self,
        settings: &SettingsService,
        ticket_ref: &str,
        stage: Option<Stage>,
    ) -> laravel::Result<Option<String>> {
        // Tier 0 (refine-settings-prompts-and-stage-models F2-A) — the
        // stage's selected model: the F1-A frontmatter `model:` key on the
        // stage's prompt file. Fail-soft like the agent tiers: a resolution
        // failure warns and falls through; unset (no frontmatter / blank key)
        // falls through to the existing chain UNCHANGED.
        if let Some(stage) = stage {
            match stage_prompts::resolve(stage).await {
                Ok(prompt) => {
                    if let Some(model) = prompt.model {
                        return Ok(Some(model));
                    }
                }
                Err(error) => {
                    tracing::warn!(
                        ticket = ticket_ref,
                        stage = ?stage,
                        "stage model resolution failed during pin resolution — falling through to the next tier: {error}"
                    );
                }
            }
        }
        match self.assigned_agent_pin(settings, ticket_ref).await {
            Some(pin) => Ok(Some(pin)),
            None => settings.opencode_model().await,
        }
    }

    /// D3 — the chain's FRONT tiers: the ticket's assigned agent's pin, then
    /// the `agent.default_assigned` agent's pin. Fail-soft: any lookup failure
    /// warns and falls through to the next tier — the chain never fails the
    /// spawn. `None` means the chain falls through to the global tier (and
    /// then the server default) — the existing tiers are unchanged.
    async fn assigned_agent_pin(&self, settings: &SettingsService, ticket_ref: &str) -> Option<String> {
        // Tier 1 — the ticket's assigned agent (free-form name; the registry
        // lookup below is what makes it a pin).
        let assigned = match self.tickets.find_by_reference(ticket_ref).await {
            Ok(Some(ticket)) => ticket.assigned_agent,
            Ok(None) => None,
            Err(error) => {
                tracing::warn!(
                    ticket = ticket_ref,
                    "ticket lookup failed during pin resolution — falling through to the next tier: {error}"
                );
                None
            }
        };
        if let Some(pin) = registry_pin(assigned.as_deref()).await {
            return Some(pin);
        }
        // Tier 2 — the default assigned agent (validated against the enabled
        // pool on save; a name removed later degrades here like tier 1).
        let default = match settings.agent_default_assigned().await {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!(
                    "agent.default_assigned resolution failed during pin resolution — falling through: {error}"
                );
                None
            }
        };
        registry_pin(default.as_deref()).await
    }

    /// Terminal lifecycle (add-agent-lifecycle-archive task 3; single-ticket
    /// lifecycle): the Done close, generic over the session driver (the B8
    /// swap pattern). When the ticket lands Done (the only Done site —
    /// `record_test_outcome` Advance), EVERY live agent of the ticket is
    /// removed from tab/group/OpenCode, in order:
    ///
    /// 1. **Every live stage roster** (the final stage's included — stage
    ///    advance archives the OUTGOING roster, never the stage's own): each
    ///    live sub-agent's herdr tab closed + handle cleared + OpenCode
    ///    session soft-archived — the R4 mechanism applied ticket-wide.
    /// 2. **The lifetime owning agent**: the ticket's owning run (role `None`)
    ///    — its OpenCode session soft-archived AND its herdr tab closed +
    ///    handle cleared, logged as one [`EventKind::OwningSessionArchived`]
    ///    event on the ticket's History.
    /// 3. **The ticket's herdr workspace**: closed AFTER the tabs are gone —
    ///    label-resolved by the ticket's reference (a lookup miss warns and
    ///    no-ops; closing never creates one). This supersedes the old
    ///    "workspaces outlive ticket completion" reading, scoped to Done.
    ///
    /// Idempotent via the local record: an archived run is stamped `Completed`
    /// and archived sub-agents leave `live_for_ticket`, so a retried Done close
    /// never re-archives them (closed workspaces skip via the label lookup's
    /// miss). Fail-soft PER ITEM: a driver failure is warned, the remaining
    /// items are still attempted, and the committed transition stands — no
    /// failure event (archival is cleanup, not the transition's payload).
    /// Gated by nothing new (Done close runs on Done regardless of the spawn
    /// gate — cleanup of what exists). Returns the number of owning sessions
    /// archived.
    pub async fn archive_ticket_owning_sessions_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_reference: &str,
        actor: Actor,
    ) -> laravel::Result<usize> {
        // Leg 1 — every live stage roster on the ticket: the R4 mechanism per
        // sub-agent (tab closed + handle cleared + session soft-archived),
        // idempotent (archived sub-agents are skipped), fail-soft per session.
        self.integration
            .archive_ticket_sub_agents(driver, herdr, ticket_reference, actor)
            .await?;

        // Leg 2 — the lifetime owning agent: the ticket's owning run (role
        // `None`), when one exists. Its OpenCode session soft-archives through
        // the documented OpenAPI.
        let mut archived = 0;
        if let Some(run) = self
            .runs
            .for_ticket(ticket_reference)
            .await?
            .into_iter()
            .find(|run| run.role.is_none())
        {
            // The local record: a `Completed` owning run's session is already
            // archived; a retried Done close skips it.
            if run.status != RunStatus::Completed {
                if let Some(session_id) = run.opencode_session_id.clone() {
                    // The herdr side first: the stateless label close catches
                    // the tab an earlier instance opened, the handle close +
                    // clear keep the local record honest. The port is
                    // infallible (warned, never propagated).
                    herdr.archive_session(&run.session_name);
                    if let Some(tab) = run.herdr_tab() {
                        herdr.close_tab(tab);
                    }
                    self.runs.clear_herdr_tab(run.db_id).await?;
                    if let Err(error) = driver.archive_session(&SessionId::new(session_id.clone())).await {
                        // Per-session fail-soft: warned, the rest still
                        // attempted — the Done transition stands.
                        tracing::warn!(
                            ticket = %ticket_reference,
                            run = run.db_id,
                            session = %session_id,
                            "Done-close archive of the owning session failed — the Done transition stands: {error}"
                        );
                    } else {
                        self.runs.set_status(run.db_id, RunStatus::Completed).await?;
                        self.events
                            .record(
                                ticket_reference,
                                EventKind::OwningSessionArchived,
                                actor,
                                format!(
                                    "owning session {} archived — the {ticket_reference} ticket closed at Done",
                                    run.session_name
                                ),
                            )
                            .await?;
                        archived += 1;
                    }
                } else {
                    tracing::debug!(
                        ticket = %ticket_reference,
                        run = run.db_id,
                        "owning run carries no OpenCode session — nothing to archive at Done close"
                    );
                }
            }
        }

        // Leg 3 — the ticket's workspace closes AFTER the tabs are gone:
        // label-resolved by the ticket's reference (the real adapter's lookup
        // miss warns and no-ops — a retried Done close finds nothing to close,
        // and closing never creates one).
        herdr.close_workspace(ticket_reference);
        Ok(archived)
    }

    /// The Done-close entry point (the test-outcome handler's fail-soft glue,
    /// the [`delivery`](crate::application::delivery) pattern): the adapters
    /// resolve through the settings service (task 3.3) — the OpenCode driver
    /// AND the herdr port (the Done close carries the herdr tab/workspace
    /// cleanup legs) — and NO failure fails the committed Done transition — the
    /// transition's own events are the record.
    pub async fn archive_ticket_owning_sessions(&self, ticket_reference: &str, actor: Actor) {
        let settings = SettingsService::new();
        let resolved = async {
            let api_url = settings.opencode_api_url().await?;
            let herdr_bin = settings.herdr_bin().await?;
            // D3 + F2-A — the pin chain with the DONE stage's selected model
            // as its top tier (the Done-close archival resolves against the
            // Done stage — the spec's precedence scenario); the front tiers
            // are fail-soft inside, the global tier propagates as before.
            let model = self
                .model_pin_chain(&settings, ticket_reference, Some(Stage::Done))
                .await?;
            Ok::<_, laravel::Error>((api_url, model, herdr_bin))
        }
        .await;
        let (api_url, model, herdr_bin) = match resolved {
            Ok(pair) => pair,
            Err(error) => {
                tracing::warn!(
                    ticket = ticket_reference,
                    "settings resolution failed — Done-close archival skipped: {error}"
                );
                return;
            }
        };
        let mut driver = OpenCodeAdapter::from_resolved(api_url, model);
        let mut herdr = RealHerdr::new(herdr_bin);
        if let Err(error) = self
            .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, ticket_reference, actor)
            .await
        {
            tracing::warn!(
                ticket = ticket_reference,
                "Done-close session archival failed — the Done transition stands: {error}"
            );
        }
    }
}

/// The L6 connection header: the API base the agent works through (resolved
/// per use — task 3.3), the seed token when one is set (env-only per N2, not
/// a settings item), the project docroot when one is configured (add-file-
/// driven-config D7 — the production steering the header carries), and the
/// heartbeat guidance for the runs the spawn minted (review finding round 2 —
/// agent-integration R6: runs heartbeat while active, and the supervisor sweep
/// marks silent runs stalled, so without the ids + endpoint every spawned run
/// would earn a false stall badge) — then a blank line, and the stage prompt
/// follows. Without a token the agent cannot authenticate: warned, and the
/// header ships without the auth line. Without a project_dir the docroot line
/// is omitted + warned (the fail-soft spawn contract — onboarding owns
/// readiness). The seed token + project_dir are injected (resolved per use at
/// the call site) so the header stays a pure, unit-testable assembly.
fn connection_header(
    ticket_ref: &str,
    owning_run_id: i64,
    roster_run_ids: &[i64],
    api_base: &str,
    seed_token: Option<String>,
    project_dir: Option<&str>,
) -> String {
    let mut header = format!("You are the owning KanByte agent for ticket {ticket_ref}. KanByte API: {api_base}\n");
    match seed_token {
        Some(token) => header.push_str(&format!("Authenticate with: Authorization: Bearer {token}.\n")),
        None => tracing::warn!(
            ticket = ticket_ref,
            "KANBYTE_SEED_TOKEN is unset — the spawned agent cannot authenticate with the KanByte API"
        ),
    }
    match project_dir {
        Some(dir) => header.push_str(&format!(
            "Your project root is {dir} — all your production work outputs there.\n"
        )),
        None => tracing::warn!(
            ticket = ticket_ref,
            "project_dir is unset — the connection header ships without the docroot line"
        ),
    }
    header.push_str(&format!(
        "Your AgentRun id is {owning_run_id}. While working, keep it active: POST {api_base}/agent-runs/{owning_run_id}/heartbeat every couple of minutes.\n"
    ));
    if !roster_run_ids.is_empty() {
        let ids: Vec<String> = roster_run_ids.iter().map(|id| id.to_string()).collect();
        header.push_str(&format!(
            "Stage roster runs: {} — the supervisor tracks these too; heartbeat them as you drive them.\n",
            ids.join(", ")
        ));
    }
    header.push('\n');
    header
}

/// The registry lookup for one pin tier (add-agent-registry D3): the entry's
/// `model` pin, or `None` — unknown name, no pin, or lookup failure all fall
/// through (fail-soft, warned): the chain never fails the spawn, and an
/// assignment naming a removed agent degrades to the documented fallback.
async fn registry_pin(name: Option<&str>) -> Option<String> {
    let name = name?;
    match SqliteAgentRepository.get(name).await {
        Ok(Some(entry)) => entry.model,
        Ok(None) => None,
        Err(error) => {
            tracing::warn!(
                agent = name,
                "registry lookup failed during pin resolution — falling through to the next tier: {error}"
            );
            None
        }
    }
}

/// L3 — the stage → [`RosterKey`] mapping for the GO trigger (the
/// agent-integration R3 table, reconciled with the flow diagram's panels per
/// align-agent-lifecycle D2): Go on a Tasks ticket EXECUTES it, so the Go
/// roster is the `ExecuteTasks` pair (TASK-EXECUTOR / TASK-EXECUTOR-REVIEWER)
/// — this is the `ExecuteTasks` key's trigger point. The ticket's AUTHORING
/// roster (`RosterKey::Tasks`, TASK-BUILDER / TASK-REVIEWER) spawns at the
/// create-tasks trigger instead (see [`LiveSpawnService::try_spawn_for_tasks`]),
/// and the outgoing authoring pair archives as the execute roster lands (the
/// outgoing-roster pass covers it). Review → `ExecuteReview`, Test →
/// `ExecuteTest` are unchanged. The generation-gated stages (Brief/Spec) have
/// no Go trigger and are not wired here (their rosters spawn at the
/// create-brief / create-spec triggers).
fn roster_key_for(stage: Stage) -> Option<RosterKey> {
    match stage {
        Stage::Tasks => Some(RosterKey::ExecuteTasks),
        Stage::Review => Some(RosterKey::ExecuteReview),
        Stage::Test => Some(RosterKey::ExecuteTest),
        Stage::Brief | Stage::Spec | Stage::Done => None,
    }
}

/// The work-routing prompt mapping (task 4.4, owner directive): Go on a stage
/// EXECUTES it, and the executed work's brief is the Flow.drawio lane whose
/// cell describes that work — the lane that PRODUCES the next stage (lane 4
/// executes the Tasks ticket and generates the Review ticket; lane 5 the Test
/// ticket; lane 6 the Done ticket). The seeds are keyed by the stage they
/// produce, so Go on a stage delivers the prompt keyed to the NEXT stage:
/// Tasks → Review (the TASK-EXECUTOR execution brief), Review → Test (the
/// REVIEWER-BUILDER brief), Test → Done (the TEST-BUILDER brief) — the
/// execution work is passed to the execute roster's specialist, never left
/// with the lifetime agent. The generation triggers (green light / create-spec
/// / create-tasks) deliver their own stage's prompt unchanged. Non-executable
/// stages never reach Go — the mapping is the identity for them.
fn execution_prompt_stage(stage: Stage) -> Stage {
    match stage {
        Stage::Tasks => Stage::Review,
        Stage::Review => Stage::Test,
        Stage::Test => Stage::Done,
        stage => stage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stage_map_covers_only_the_go_triggerable_stages() {
        assert_eq!(
            roster_key_for(Stage::Tasks),
            Some(RosterKey::ExecuteTasks),
            "Go on a Tasks ticket EXECUTES it — the ExecuteTasks pair is the key's trigger point"
        );
        assert_eq!(roster_key_for(Stage::Review), Some(RosterKey::ExecuteReview));
        assert_eq!(roster_key_for(Stage::Test), Some(RosterKey::ExecuteTest));
        assert_eq!(
            roster_key_for(Stage::Brief),
            None,
            "the generation-gated stages are not wired to Go"
        );
        assert_eq!(roster_key_for(Stage::Spec), None);
        assert_eq!(roster_key_for(Stage::Done), None);
    }

    /// add-file-driven-config D7 — the docroot line: set project_dir ⇒ the
    /// header steers the agent at the production docroot; unset ⇒ the line is
    /// omitted (the unset warning is the fail-soft side effect, the observable
    /// contract is the line's absence).
    #[test]
    fn the_header_carries_the_docroot_line_only_when_project_dir_is_set() {
        let header = connection_header("KB-1", 5, &[], "http://127.0.0.1:8000/api", None, Some("/srv/kanbyte"));
        assert!(
            header.contains("Your project root is /srv/kanbyte — all your production work outputs there."),
            "the docroot line steers the agent: {header}"
        );

        let header = connection_header("KB-1", 5, &[], "http://127.0.0.1:8000/api", None, None);
        assert!(
            !header.contains("Your project root is"),
            "the header ships without the docroot line when unset: {header}"
        );
    }

    /// Task 4.4 — the work-routing prompt mapping: Go on a stage delivers the
    /// prompt keyed to the stage the executed work produces (the Flow.drawio
    /// lane describing it), so the execution brief reaches the execute
    /// roster's specialist; non-executable stages map to themselves.
    #[test]
    fn the_execution_prompt_maps_each_go_stage_to_the_lane_describing_it() {
        assert_eq!(execution_prompt_stage(Stage::Tasks), Stage::Review);
        assert_eq!(execution_prompt_stage(Stage::Review), Stage::Test);
        assert_eq!(execution_prompt_stage(Stage::Test), Stage::Done);
        assert_eq!(execution_prompt_stage(Stage::Brief), Stage::Brief);
        assert_eq!(execution_prompt_stage(Stage::Spec), Stage::Spec);
        assert_eq!(execution_prompt_stage(Stage::Done), Stage::Done);
    }
}
