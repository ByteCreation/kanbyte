//! Live stage-execution spawn (add-live-agent-spawn; L1–L7): the production
//! trigger the agent-integration service layer was built for — pressing Go
//! AFTER `start_execution` commits (ticket In-progress + `StageTriggered`)
//! archives the previous stage's sub-agents (R4), creates the ticket's
//! owning OpenCode session (`{REF} Brief KANBYTE` — add-session-naming),
//! accepts the ticket
//! (owning `AgentRun` + herdr tab, R1), spawns the stage's roster (R2/R3),
//! and delivers the stage's latest versioned prompt (R5) to the owning
//! session behind a connection header (L6) so the agent can work the ticket
//! through the API.
//!
//! Gated by the `live_spawn` setting (add-settings-page task 3.3: resolved
//! per use through [`SettingsService`] — db override → env → default, so the
//! `KANBYTE_LIVE_SPAWN` gate flips live without a restart; default off — L5:
//! a spawned agent is real LLM work on this node, so tests stay hermetic and
//! the cost explicit). Same per-use resolution for the roster's high-thinking
//! availability, the adapter's endpoint/model pinning, the herdr binary, and
//! the connection header's API base.
//! Spawn is attempted only when the ticket's TARGET roster (its stage's Go
//! roster) has no runs yet (L4, roster-context keyed — close-e2e-flow-
//! divergences D2: a retried Go never duplicates a roster, but a different
//! roster context on the same ticket still spawns; `accept_ticket`'s own
//! idempotency is the second line). Fail-soft by contract (L7): any adapter failure is
//! audited as an [`EventKind::AgentSpawnFailed`] event on the ticket +
//! `tracing::warn` — the Go request never fails (the transition already
//! committed; [`delivery`](crate::application::delivery) is the precedent).
//!
//! The terminal lifecycle's archive half (add-agent-lifecycle-archive,
//! extended by align-agent-lifecycle D3): at the chain-close transition
//! (`PipelineEngine::record_test_outcome` Advance — the only Done-generation
//! site), `archive_chain_owning_sessions_with` closes EVERY live agent of the
//! chain — every stage roster (tab closed + handle cleared + session
//! soft-archived, TEST-* included), the lifetime owning agent (tab + handle +
//! session), and the chain's herdr workspaces after the tabs are gone —
//! idempotent, fail-soft per item, warned.
//!
//! Decisions taken here (each documented at its step):
//!
//! - Stage → [`RosterKey`] mapping (L3, the agent-integration R3 table):
//!   Tasks → `ExecuteTasks`, Review → `ExecuteReview`, Test → `ExecuteTest`
//!   (Go on a Tasks ticket EXECUTES it — the execute pair is the
//!   `ExecuteTasks` key's trigger point; the Tasks ticket's AUTHORING roster
//!   spawns at the create-tasks trigger instead, and the two roster contexts
//!   swap as the execute roster lands: the outgoing authoring pair archives,
//!   close-e2e-flow-divergences D2). The generation-gated stages (Brief/Spec)
//!   have no Go trigger and are not wired.
//! - Session naming (add-session-naming): every session is named
//!   `{ref} {ticket type} {session identifier}` — the lifetime owning session
//!   `{root} Brief KANBYTE` (fixed at acceptance, no per-stage churn) and
//!   roster sessions `{ticket ref} {ticket's stage} {role display name}`
//!   (deterministic by construction; reproducibility over charm).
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
use crate::application::stage_prompts::StagePromptStore;
use crate::config::services::KanbyteAuth;
use crate::domain::{
    Actor, AgentRepository, AgentRun, EventKind, Herdr, Roster, RosterKey, RunStatus, SessionDriver, SessionId, Stage,
    StandardRoster, TicketChain, owning_session_name,
};
use crate::infra::herdr::RealHerdr;
use crate::infra::opencode::OpenCodeAdapter;
use crate::infra::sqlite::agent_registry::SqliteAgentRepository;
use crate::infra::sqlite::chain::ChainRepository;
use crate::infra::sqlite::runs::{AgentRunRepository, AgentRunView};
use crate::infra::sqlite::tickets::TicketRepository;

/// The live-spawn service: the Go trigger's fail-soft entry point over the
/// generic [`spawn_for_stage_with`](Self::spawn_for_stage_with) core. State
/// changes go through the [`AgentIntegrationService`] and the Phase C
/// repositories; the spawn failure audit goes through [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveSpawnService {
    runs: AgentRunRepository,
    events: EventLogService,
    integration: AgentIntegrationService,
    prompts: StagePromptStore,
    tickets: TicketRepository,
    chains: ChainRepository,
}

impl LiveSpawnService {
    pub fn new() -> Self {
        Self::default()
    }

    /// The L2 spawn sequence, generic over the session driver (the B8 swap
    /// pattern), RETARGETED to the chain's lifetime agent
    /// (align-agent-lifecycle D1): resolve (or lazily ensure) the chain's
    /// LIFETIME owning agent on the chain ROOT — no fresh owning session per
    /// stage — then archive the previous stage's sub-agents (R4), spawn the
    /// stage's roster parented by the lifetime session (R2/R3), swap out any
    /// outgoing same-ticket roster as the incoming pair lands (the Tasks
    /// ticket's authoring pair under the ExecuteTasks roster —
    /// close-e2e-flow-divergences D2), and deliver the stage's latest
    /// versioned prompt to the LIFETIME session behind the connection header
    /// (R5/L6). The caller owns the flag check and the idempotency guard
    /// ([`LiveSpawnService::try_spawn`]).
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

        // 1. The chain's LIFETIME owning agent (align-agent-lifecycle D1):
        //    resolved on the chain ROOT, lazily ensured when the chain has
        //    none (pre-change chains, gate-off history). It survives EVERY
        //    stage transition — only chain close archives it.
        let (owning_run, session) = self
            .resolve_or_ensure_lifetime(driver, herdr, ticket_ref, actor)
            .await?;

        // 2. R4 — the predecessor's live sub-agents archive first (idempotent):
        //    herdr tabs AND OpenCode sessions (add-agent-lifecycle-archive).
        self.integration
            .archive_previous_stage(driver, herdr, ticket_ref, actor)
            .await?;

        // 3. R2/R3 — the stage roster, parented by the LIFETIME session and
        //    landing in the stage ticket's workspace. The session names are
        //    deterministic by construction (`{ref} {ticket type} {role}` —
        //    add-session-naming), so a retried spawn reuses the same names;
        //    the L4 guard keeps a retried Go from re-spawning. The roster run
        //    ids join the header (the supervisor tracks them too). The
        //    high-thinking availability resolves per use (task 3.3).
        let roster_runs = self
            .spawn_stage_roster(driver, herdr, ticket_ref, roster_key, &session, actor)
            .await?;
        let roster_run_ids: Vec<i64> = roster_runs.iter().map(|run| run.db_id).collect();

        // 3b. The same-ticket roster swap (close-e2e-flow-divergences D2 —
        //    the intra-ticket analogue of R4): when the incoming roster
        //    replaces one on THIS ticket (the ExecuteTasks roster landing on
        //    an authored Tasks ticket), the outgoing roster's live sub-agents
        //    archive as the incoming pair lands. AFTER the spawn on purpose:
        //    a failed roster spawn (L7 fail-soft) must not archive the
        //    outgoing pair without a replacement.
        if let Some(outgoing) = replaced_roster_on_ticket(roster_key) {
            self.integration
                .archive_roster_on_ticket(
                    driver,
                    herdr,
                    ticket_ref,
                    outgoing,
                    "archived on the roster swap",
                    actor,
                )
                .await?;
        }

        // 4. The stage's latest versioned prompt, behind the connection header
        //    — delivered to the LIFETIME session; the header carries the
        //    LIFETIME run's id for the heartbeat guidance (D1).
        self.deliver_stage_prompt(
            driver,
            &session,
            owning_run.db_id,
            ticket_ref,
            ticket.stage,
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

        // L4 — the guard, roster-context keyed (close-e2e-flow-divergences
        // D2): skip only when the TARGET roster (the stage's Go roster)
        // already has runs on the ticket. A retried `go` for the same roster
        // stays a no-op; a DIFFERENT roster context on the ticket (the Tasks
        // ticket's authoring pair, carrying runs from create-tasks) does not
        // block the Go roster. Kept off the LIFETIME run: that lives on the
        // chain ROOT, so the guard never sees it (align-agent-lifecycle
        // idempotency note).
        if self.target_roster_spawned(ticket_ref).await? {
            return Ok(());
        }

        // The adapters take their resolved settings (task 3.3).
        let (mut driver, mut herdr) = self.build_adapters(&settings, ticket_ref).await?;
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

    /// The brief-creation spawn (align-agent-lifecycle D1/D2): the chain's
    /// LIFETIME owning agent + the BRIEF roster (BRIEF-REVIEWER, auto-review at
    /// brief generation), spawned alongside each other — NO prompt (the brief is
    /// not green-lit yet; the green-light trigger delivers it). Gated by
    /// `live_spawn` (cost stays explicit; off = state machine only, exactly
    /// today's behavior), idempotent per chain, fail-soft by contract. The brief
    /// ticket IS the chain root, so the lifetime run lands on it.
    pub async fn try_spawn_for_brief(&self, brief_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        // Idempotent per chain: the first brief spawn finds no runs on the
        // (root) brief ticket; a retried spawn finds the lifetime run + the
        // BRIEF roster and skips.
        if !self.runs.for_ticket(brief_ref).await?.is_empty() {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, brief_ref).await?;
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
    /// lifetime agent, archive the predecessor's roster (BRIEF-REVIEWER — the
    /// spec trigger swaps rosters), spawn the SPEC roster in the spec ticket's
    /// workspace, and deliver the versioned SPEC stage prompt to the lifetime
    /// session. Gated + fail-soft, idempotent per spec ticket.
    pub async fn try_spawn_for_spec(&self, spec_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        if !self.runs.for_ticket(spec_ref).await?.is_empty() {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, spec_ref).await?;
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
    /// spawned in the tasks ticket's workspace, with the versioned TASKS stage
    /// prompt delivered to the lifetime session. (Go on the same ticket later
    /// spawns the EXECUTE roster — `RosterKey::ExecuteTasks` — the Tasks
    /// ticket's second roster context.) Gated + fail-soft, idempotent per tasks
    /// ticket.
    pub async fn try_spawn_for_tasks(&self, tasks_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        if !self.runs.for_ticket(tasks_ref).await?.is_empty() {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, tasks_ref).await?;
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

    /// The green-light trigger (align-agent-lifecycle D1): deliver the versioned
    /// BRIEF stage prompt to the lifetime session ("it's over to the agent to
    /// generate KanByte actions"). No roster spawns (the BRIEF roster already
    /// landed at brief creation). Gated + fail-soft; the lifetime agent is
    /// lazily ensured when the chain has none (gate-off history).
    pub async fn try_prompt_after_green_light(&self, brief_ref: &str, actor: Actor) -> laravel::Result<()> {
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }
        let (mut driver, mut herdr) = self.build_adapters(&settings, brief_ref).await?;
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
    /// OpenCode driver (endpoint + model pin through the add-agent-registry
    /// chain D3 — the ticket's assigned agent's pin, then the default assigned
    /// agent's pin, then the global `opencode_model`, then the server default)
    /// and the herdr adapter (bin).
    async fn build_adapters(
        &self,
        settings: &SettingsService,
        audit_ref: &str,
    ) -> laravel::Result<(OpenCodeAdapter, RealHerdr)> {
        let model = match self.assigned_agent_pin(settings, audit_ref).await {
            Some(pin) => Some(pin),
            None => settings.opencode_model().await?,
        };
        let driver = OpenCodeAdapter::from_resolved(settings.opencode_api_url().await?, model);
        let herdr = RealHerdr::new(settings.herdr_bin().await?);
        Ok((driver, herdr))
    }

    /// The chain root `ticket_ref` traces back to (design decision 5): the
    /// recorded origin, or the ticket itself when it is a chain root.
    async fn chain_root_of(&self, ticket_ref: &str) -> laravel::Result<String> {
        let graph = self.chains.graph().await?;
        Ok(graph.origin(ticket_ref).unwrap_or_else(|| ticket_ref.to_string()))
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

    /// L4 guard resolution (close-e2e-flow-divergences D2): has the ticket's
    /// TARGET roster — its stage's Go roster (`roster_key_for`) — already
    /// spawned? A missing ticket or a stage without a Go roster answers false:
    /// the spawn path 404/422s fail-soft with the same audit shape as before
    /// the guard was roster-context keyed.
    async fn target_roster_spawned(&self, ticket_ref: &str) -> laravel::Result<bool> {
        let Some(ticket) = self.tickets.find_by_reference(ticket_ref).await? else {
            return Ok(false);
        };
        let Some(roster_key) = roster_key_for(ticket.stage) else {
            return Ok(false);
        };
        let roles = StandardRoster::roles_for(roster_key);
        Ok(self
            .runs
            .for_ticket(ticket_ref)
            .await?
            .into_iter()
            .any(|run| run.role.is_some_and(|role| roles.contains(&role))))
    }

    /// Resolve the chain's LIFETIME owning agent (align-agent-lifecycle D1):
    /// the owning run (role `None`) on the chain ROOT — the one that survives
    /// every stage transition — or, when the chain has none (pre-change chains,
    /// gate-off history), lazily ensure one through the same gated/fail-soft
    /// path: create the owning OpenCode session (`{root} Brief KANBYTE` —
    /// add-session-naming D3, fixed at acceptance) and accept it on the root
    /// reference. Returns the lifetime run + its session.
    async fn resolve_or_ensure_lifetime<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        ticket_ref: &str,
        actor: Actor,
    ) -> laravel::Result<(AgentRunView, SessionId)> {
        let root = self.chain_root_of(ticket_ref).await?;
        if let Some(run) = self.owning_run_on(&root).await? {
            let session_id = run.opencode_session_id.clone().ok_or_else(|| {
                laravel::abort_with(502, format!("the lifetime run for {root} carries no OpenCode session"))
            })?;
            return Ok((run, SessionId::new(session_id)));
        }
        // Lazily ensure — the brief-time spawn's shape, reached lazily for a
        // chain created before the gate (or before this change). The root must
        // exist: a lazy ensure on a missing root is a 404, never a dangling
        // owning run.
        self.tickets
            .find_by_reference(&root)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("chain root {root} does not exist")))?;
        let session = driver
            .create_session(&owning_session_name(&root))
            .await
            .map_err(|error| {
                laravel::abort_with(502, format!("lifetime session creation failed for {root}: {error}"))
            })?;
        let run = self
            .integration
            .accept_ticket(driver, herdr, session.clone(), &root, actor)
            .await?;
        Ok((run, session))
    }

    /// Spawn a stage's roster (R2/R3): one sub-agent per role of `roster_key`,
    /// parented by `owning_session`, each on its own herdr tab inside the
    /// ticket's workspace. The ticket's stage (read from the ticket itself) is
    /// the type element of the session names (add-session-naming). Returns the
    /// roster's runs in roster order.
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

    /// Deliver a stage's latest versioned prompt behind the connection header
    /// (R5/L6) — self-healing an unseeded store (review finding: the seeder has
    /// no boot hook, so a fresh install's first trigger seeds idempotently and
    /// retries once) — to `session`. The header carries the LIFETIME run's id
    /// for the heartbeat guidance (D1).
    async fn deliver_stage_prompt<D: SessionDriver>(
        &self,
        driver: &mut D,
        session: &SessionId,
        owning_run_id: i64,
        ticket_ref: &str,
        stage: Stage,
        roster_run_ids: &[i64],
    ) -> laravel::Result<()> {
        let mut prompt = self.prompts.current(stage).await?;
        if prompt.is_none() {
            self.prompts.seed_if_empty().await?;
            prompt = self.prompts.current(stage).await?;
        }
        let prompt =
            prompt.ok_or_else(|| laravel::abort_with(404, format!("the {stage:?} stage prompt is not seeded")))?;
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
            .send_prompt(session, &format!("{header}{}", prompt.content))
            .await
            .map_err(|error| laravel::abort_with(502, format!("prompt delivery failed for {ticket_ref}: {error}")))?;
        Ok(())
    }

    /// The brief-creation core (generic over the driver): the lifetime owning
    /// agent on the (root) brief ticket + the BRIEF roster (BRIEF-REVIEWER), no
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
    /// driver): resolve/ensure the lifetime agent, archive the predecessor's
    /// live sub-agents (R4 — the mechanism is unchanged, more stages feed it),
    /// spawn this trigger's roster in the ticket's workspace (the roster's
    /// session names carry the ticket's own stage — add-session-naming), and
    /// deliver the versioned stage prompt to the lifetime session.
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
        self.integration
            .archive_previous_stage(driver, herdr, ticket_ref, actor)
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

    /// D3 — the full Go-time model-pin chain (add-agent-registry): the
    /// ticket's ASSIGNED agent's pin → the `agent.default_assigned` agent's
    /// pin → the global `opencode_model` setting → the server default (`None`).
    /// The front two tiers are fail-soft inside (a lookup failure warns and
    /// falls through; an assignment naming a removed agent degrades to the
    /// documented fallback — no FK); the global tier keeps its existing
    /// error behavior (the caller's `?` propagates it — unchanged). Exposed so
    /// the tier tests drive the chain directly; `try_spawn` and the
    /// chain-close archival both build their adapter from it.
    pub async fn resolve_model_pin(&self, ticket_ref: &str) -> laravel::Result<Option<String>> {
        let settings = SettingsService::new();
        match self.assigned_agent_pin(&settings, ticket_ref).await {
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

    /// Terminal lifecycle (add-agent-lifecycle-archive task 3, extended by
    /// align-agent-lifecycle D3): the chain-close cleanup, generic over the
    /// session driver (the B8 swap pattern). When the chain closes (the Done
    /// ticket born terminal at `record_test_outcome` Advance, the only
    /// Done-generation site), EVERY live agent of the chain is removed from
    /// tab/group/OpenCode, in order:
    ///
    /// 1. **Every live stage roster chain-wide** (D3.1 — TEST-* included:
    ///    stage advance archives the predecessor's roster, never the stage's
    ///    own): each live sub-agent's herdr tab closed + handle cleared +
    ///    OpenCode session soft-archived — the R4 mechanism applied
    ///    chain-wide.
    /// 2. **The owning agents** (D3.2): the chain's LIFETIME owning run
    ///    (root, role `None`) plus any per-stage owning runs an older chain
    ///    recorded (compat — the per-ticket lookup stands) — their OpenCode
    ///    sessions soft-archived AND their herdr tabs closed + handles cleared
    ///    (the owning-tab gap: chain close carries no herdr port before this
    ///    change).
    /// 3. **The chain's herdr workspaces** (D3.3): closed AFTER the tabs are
    ///    gone — label-resolved per the chain's ticket references (a lookup
    ///    miss warns and no-ops; closing never creates one). This supersedes
    ///    add-herdr-ticket-workspaces' never-close reading, scoped to Done.
    ///
    /// Each archived session logs one [`EventKind::OwningSessionArchived`]
    /// event on THAT ticket's History, with the transition's actor (the
    /// sub-agent leg logs `SubAgentArchived` — reused kinds, no new audit
    /// vocabulary).
    ///
    /// Idempotent via the local record (D3): an archived run is stamped
    /// `Completed` and archived sub-agents leave `live_for_ticket`, so a
    /// retried chain close never re-archives them (closed workspaces skip via
    /// the label lookup's miss). Fail-soft PER ITEM (D4): a driver failure is
    /// warned, the remaining items are still attempted, and the committed
    /// transition stands — no failure event (archival is cleanup, not the
    /// transition's payload). Gated by nothing new (chain close runs on Done
    /// regardless of the spawn gate — cleanup of what exists). Returns the
    /// number of owning sessions archived.
    pub async fn archive_chain_owning_sessions_with<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        test_ticket_reference: &str,
        actor: Actor,
    ) -> laravel::Result<usize> {
        let graph = self.chains.graph().await?;
        let root = graph
            .origin(test_ticket_reference)
            .unwrap_or_else(|| test_ticket_reference.to_string());

        // Leg 1 (D3.1) — every live stage roster chain-wide: the R4 mechanism
        // per sub-agent (tab closed + handle cleared + session soft-archived),
        // idempotent (archived sub-agents are skipped), fail-soft per session.
        self.integration
            .archive_chain_sub_agents(driver, herdr, test_ticket_reference, actor)
            .await?;

        // Leg 2 (D3.2) — the owning agents: the lifetime run (root) plus any
        // per-stage owning runs an older chain recorded. Each one's OpenCode
        // session recorded for the chain's executed tickets soft-archives
        // through the documented OpenAPI.
        let mut archived = 0;
        for reference in graph.traverse(&root) {
            // The ticket's owning run (role `None`), when one exists — the
            // chain's EXECUTED tickets are exactly those with runs.
            let Some(run) = self
                .runs
                .for_ticket(&reference)
                .await?
                .into_iter()
                .find(|run| run.role.is_none())
            else {
                continue;
            };
            // D3 — the local record: a `Completed` owning run's session is
            // already archived; a retried chain close skips it.
            if run.status == RunStatus::Completed {
                continue;
            }
            let Some(session_id) = run.opencode_session_id.clone() else {
                tracing::debug!(
                    ticket = %reference,
                    run = run.db_id,
                    "owning run carries no OpenCode session — nothing to archive at chain close"
                );
                continue;
            };
            // The herdr side first (D3.2 — the owning-tab gap): the stateless
            // label close catches the tab an earlier instance opened, the
            // handle close + clear keep the local record honest. The port is
            // infallible (warned, never propagated).
            herdr.archive_session(&run.session_name);
            if let Some(tab) = run.herdr_tab() {
                herdr.close_tab(tab);
            }
            self.runs.clear_herdr_tab(run.db_id).await?;
            if let Err(error) = driver.archive_session(&SessionId::new(session_id.clone())).await {
                // D4 — per-session fail-soft: warned, the rest still attempted.
                tracing::warn!(
                    ticket = %reference,
                    run = run.db_id,
                    session = %session_id,
                    "chain-close archive of the owning session failed — the Done transition stands: {error}"
                );
                continue;
            }
            self.runs.set_status(run.db_id, RunStatus::Completed).await?;
            self.events
                .record(
                    &reference,
                    EventKind::OwningSessionArchived,
                    actor,
                    format!(
                        "owning session {} archived — the {reference} chain closed at Done",
                        run.session_name
                    ),
                )
                .await?;
            archived += 1;
        }

        // Leg 3 (D3.3) — the chain's workspaces close AFTER the tabs are gone:
        // label-resolved per chain ref (the real adapter's lookup miss warns
        // and no-ops — a retried chain close finds nothing to close, and
        // closing never creates one). Non-chain tickets' workspaces are
        // untouched (the traversal stops at the chain).
        for reference in graph.traverse(&root) {
            herdr.close_workspace(&reference);
        }
        Ok(archived)
    }

    /// The chain-close entry point (the test-outcome handler's fail-soft glue,
    /// the [`delivery`](crate::application::delivery) pattern): the adapters
    /// resolve through the settings service (task 3.3) — the OpenCode driver
    /// AND the herdr port (align-agent-lifecycle D3: chain close carries the
    /// herdr tab/workspace cleanup legs) — and NO failure fails the committed
    /// Done transition — the transition's own events are the record (D4).
    pub async fn archive_chain_owning_sessions(&self, test_ticket_reference: &str, actor: Actor) {
        let settings = SettingsService::new();
        let resolved = async {
            let api_url = settings.opencode_api_url().await?;
            let herdr_bin = settings.herdr_bin().await?;
            // D3 (add-agent-registry) — the pin chain's front tiers first
            // (fail-soft inside), then the global tier as before; the archival
            // adapter carries the resolved pin like the spawn's.
            let model = match self.assigned_agent_pin(&settings, test_ticket_reference).await {
                Some(pin) => Some(pin),
                None => settings.opencode_model().await?,
            };
            Ok::<_, laravel::Error>((api_url, model, herdr_bin))
        }
        .await;
        let (api_url, model, herdr_bin) = match resolved {
            Ok(pair) => pair,
            Err(error) => {
                tracing::warn!(
                    ticket = test_ticket_reference,
                    "settings resolution failed — chain-close archival skipped: {error}"
                );
                return;
            }
        };
        let mut driver = OpenCodeAdapter::from_resolved(api_url, model);
        let mut herdr = RealHerdr::new(herdr_bin);
        if let Err(error) = self
            .archive_chain_owning_sessions_with(&mut driver, &mut herdr, test_ticket_reference, actor)
            .await
        {
            tracing::warn!(
                ticket = test_ticket_reference,
                "chain-close session archival failed — the Done transition stands: {error}"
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
/// — this is the `ExecuteTasks` key's trigger point. The Tasks ticket's
/// AUTHORING roster (`RosterKey::Tasks`, TASK-BUILDER / TASK-REVIEWER) spawns
/// at the create-tasks trigger instead (see [`LiveSpawnService::try_spawn_for_tasks`]). Review → `ExecuteReview`,
/// Test → `ExecuteTest` are unchanged. The generation-gated stages (Brief/Spec)
/// have no Go trigger and are not wired here (their rosters spawn at the
/// create-brief / create-spec triggers).
fn roster_key_for(stage: Stage) -> Option<RosterKey> {
    match stage {
        Stage::Tasks => Some(RosterKey::ExecuteTasks),
        Stage::Review => Some(RosterKey::ExecuteReview),
        Stage::Test => Some(RosterKey::ExecuteTest),
        Stage::Brief | Stage::Spec | Stage::Done => None,
    }
}

/// The same-ticket roster swap (close-e2e-flow-divergences D2): the roster
/// context the given roster REPLACES on its own ticket when it lands — the
/// ExecuteTasks roster swaps out the Tasks ticket's authoring pair (the
/// create-tasks roster), the intra-ticket analogue of R4's predecessor
/// archival. The other Go rosters are alone on their tickets (a Review/Test
/// ticket carries no other roster), so they swap nothing.
fn replaced_roster_on_ticket(roster_key: RosterKey) -> Option<RosterKey> {
    match roster_key {
        RosterKey::ExecuteTasks => Some(RosterKey::Tasks),
        _ => None,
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

    #[test]
    fn only_the_execute_tasks_roster_swaps_an_outgoing_same_ticket_roster() {
        assert_eq!(
            replaced_roster_on_ticket(RosterKey::ExecuteTasks),
            Some(RosterKey::Tasks),
            "the Go roster on an authored Tasks ticket swaps out the authoring pair (close-e2e-flow-divergences D2)"
        );
        assert_eq!(replaced_roster_on_ticket(RosterKey::ExecuteReview), None);
        assert_eq!(replaced_roster_on_ticket(RosterKey::ExecuteTest), None);
        assert_eq!(replaced_roster_on_ticket(RosterKey::Tasks), None);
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
}
