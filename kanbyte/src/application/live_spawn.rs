//! Live stage-execution spawn (add-live-agent-spawn; L1–L7): the production
//! trigger the agent-integration service layer was built for — pressing Go
//! AFTER `start_execution` commits (ticket In-progress + `StageTriggered`)
//! archives the previous stage's sub-agents (R4), creates the ticket's
//! owning OpenCode session (title `<REF> KanByte agent`), accepts the ticket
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
//! Spawn is attempted only when the ticket has NO agent runs yet (L4 — a
//! retried Go never duplicates a roster; `accept_ticket`'s own idempotency
//! is the second line). Fail-soft by contract (L7): any adapter failure is
//! audited as an [`EventKind::AgentSpawnFailed`] event on the ticket +
//! `tracing::warn` — the Go request never fails (the transition already
//! committed; [`delivery`](crate::application::delivery) is the precedent).
//!
//! Decisions taken here (each documented at its step):
//!
//! - Stage → [`RosterKey`] mapping (L3, the agent-integration R3 table):
//!   Tasks → `Tasks`, Review → `ExecuteReview`, Test → `ExecuteTest`. The
//!   generation-gated stages (Brief/Spec) have no Go trigger and are not
//!   wired; `RosterKey::ExecuteTasks` (the Tasks ticket's second roster
//!   context) has no app-side trigger yet — a recorded follow-up.
//! - The owning session's short title and the roster's agent-chosen names
//!   are deterministic (ticket title's first words, truncated; a small name
//!   pool seeded by the reference's FNV-1a hash) — reproducibility over
//!   charm for machine-derived names, stable across retries.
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
use crate::domain::{Actor, EventKind, Herdr, Roster, RosterKey, SessionDriver, Stage, StandardRoster};
use crate::infra::herdr::RealHerdr;
use crate::infra::opencode::OpenCodeAdapter;
use crate::infra::sqlite::runs::AgentRunRepository;
use crate::infra::sqlite::tickets::TicketRepository;

/// The agent-chosen-name pool (L2): small and fixed; the reference's hash
/// picks the roster's names so a retried spawn reuses the same names.
const NAME_POOL: [&str; 8] = ["ada", "bo", "cod", "fin", "gap", "hop", "ivy", "jot"];

/// The owning session's very short title (L2): the ticket title's first
/// words, truncated — deterministic, no LLM call.
const SHORT_TITLE_WORDS: usize = 3;
const SHORT_TITLE_MAX_CHARS: usize = 24;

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
}

impl LiveSpawnService {
    pub fn new() -> Self {
        Self::default()
    }

    /// The L2 spawn sequence, generic over the session driver (the B8 swap
    /// pattern): archive the previous stage → create the owning session →
    /// accept the ticket → spawn the roster → deliver the stage prompt behind
    /// the connection header. The caller owns the flag check and the
    /// idempotency guard ([`LiveSpawnService::try_spawn`]).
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

        // 1. R4 — the predecessor's live sub-agents archive first (idempotent).
        self.integration
            .archive_previous_stage(herdr, ticket_ref, actor)
            .await?;

        // 2. The owning KanByte agent's OpenCode session.
        let session = driver
            .create_session(&format!("{ticket_ref} KanByte agent"))
            .await
            .map_err(|error| {
                laravel::abort_with(502, format!("owning session creation failed for {ticket_ref}: {error}"))
            })?;

        // 3. R1 — acceptance: the rename, the owning run + tab, the event.
        //    The run id feeds the header's heartbeat guidance (the
        //    supervisor marks silent runs stalled — the agent must keep it
        //    alive).
        let owning_run = self
            .integration
            .accept_ticket(
                driver,
                herdr,
                session.clone(),
                ticket_ref,
                &short_title_from(&ticket.title),
                actor,
            )
            .await?;

        // 4. R2/R3 — the stage roster (L3 mapping; the reference-seeded name
        // pool keeps names reproducible across retries — L4). The roster run
        // ids join the header (the supervisor tracks them too). The
        // high-thinking availability resolves per use (task 3.3).
        let roles = StandardRoster::roles_for(roster_key);
        let names = roster_names(ticket_ref, roles.len());
        let settings = SettingsService::new();
        let roster_runs = self
            .integration
            .spawn_roster(
                driver,
                herdr,
                RosterSpawn {
                    ticket_reference: ticket_ref,
                    roster_key,
                    owning_session: &session,
                    names: &names,
                    high_available: settings.high_thinking().await?,
                },
                actor,
            )
            .await?;
        let roster_run_ids: Vec<i64> = roster_runs.iter().map(|run| run.db_id).collect();

        // 5. The stage's latest versioned prompt, behind the connection header.
        //    Self-heal (review finding): the store's seeder has no boot hook,
        //    so a fresh install's first Go seeds idempotently and retries once.
        let mut prompt = self.prompts.current(ticket.stage).await?;
        if prompt.is_none() {
            self.prompts.seed_if_empty().await?;
            prompt = self.prompts.current(ticket.stage).await?;
        }
        let prompt = prompt
            .ok_or_else(|| laravel::abort_with(404, format!("the {:?} stage prompt is not seeded", ticket.stage)))?;
        // The API base resolves per use (task 3.3 — a db override reaches the
        // next spawn's header without a restart).
        let api_base = settings.kanbyte_api_base().await?;
        let header = connection_header(ticket_ref, owning_run.db_id, &roster_run_ids, &api_base);
        driver
            .send_prompt(&session, &format!("{header}{}", prompt.content))
            .await
            .map_err(|error| laravel::abort_with(502, format!("prompt delivery failed for {ticket_ref}: {error}")))?;
        Ok(())
    }

    /// The Go-trigger entry point (L1/L5/L7): gated by `KANBYTE_LIVE_SPAWN`,
    /// idempotent on existing runs (L4), fail-soft by contract — a spawn
    /// failure is audited as [`EventKind::AgentSpawnFailed`] on the ticket
    /// and warned, never propagated (the transition already committed).
    pub async fn try_spawn(&self, ticket_ref: &str, actor: Actor) -> laravel::Result<()> {
        // L5 — off (the default), Go stays state machine + event only. The
        // gate resolves per use (task 3.3): a db override flips it live.
        let settings = SettingsService::new();
        if !settings.live_spawn().await? {
            return Ok(());
        }

        // L4 — the guard: a ticket with runs already has its spawn (a retried
        // Go is a no-op for spawn).
        if !self.runs.for_ticket(ticket_ref).await?.is_empty() {
            return Ok(());
        }

        // The adapters take their resolved settings (task 3.3): endpoint +
        // model + herdr bin through the settings service; the OpenCode
        // timeout and password stay config/env tier (D5).
        let mut driver =
            OpenCodeAdapter::from_resolved(settings.opencode_api_url().await?, settings.opencode_model().await?);
        let mut herdr = RealHerdr::new(settings.herdr_bin().await?);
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
}

/// The L6 connection header: the API base the agent works through (resolved
/// per use — task 3.3), the seed token when one is set (env-only per N2, not
/// a settings item), and the heartbeat guidance for the runs the spawn minted
/// (review finding round 2 — agent-integration R6: runs heartbeat while
/// active, and the supervisor sweep marks silent runs stalled, so without the
/// ids + endpoint every spawned run would earn a false stall badge) — then a
/// blank line, and the stage prompt follows. Without a token the agent cannot
/// authenticate: warned, and the header ships without the auth line.
fn connection_header(ticket_ref: &str, owning_run_id: i64, roster_run_ids: &[i64], api_base: &str) -> String {
    let mut header = format!("You are the owning KanByte agent for ticket {ticket_ref}. KanByte API: {api_base}\n");
    let seed_token = laravel::config()
        .section::<KanbyteAuth>()
        .seed_token
        .clone()
        .filter(|token| !token.trim().is_empty());
    match seed_token {
        Some(token) => header.push_str(&format!("Authenticate with: Authorization: Bearer {token}.\n")),
        None => tracing::warn!(
            ticket = ticket_ref,
            "KANBYTE_SEED_TOKEN is unset — the spawned agent cannot authenticate with the KanByte API"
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

/// L3 — the stage → [`RosterKey`] mapping (the agent-integration R3 table):
/// the Go-triggerable stages only. `RosterKey::ExecuteTasks` (the Tasks
/// ticket's second roster context) has no app-side trigger yet — recorded
/// follow-up, not silently dropped.
fn roster_key_for(stage: Stage) -> Option<RosterKey> {
    match stage {
        Stage::Tasks => Some(RosterKey::Tasks),
        Stage::Review => Some(RosterKey::ExecuteReview),
        Stage::Test => Some(RosterKey::ExecuteTest),
        Stage::Brief | Stage::Spec | Stage::Done => None,
    }
}

/// The owning session's very short title (L2): the ticket title's first
/// words, truncated — deterministic, no LLM call.
fn short_title_from(title: &str) -> String {
    title
        .split_whitespace()
        .take(SHORT_TITLE_WORDS)
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(SHORT_TITLE_MAX_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The roster's agent-chosen names (L2): consecutive entries of the pool
/// starting at the reference's FNV-1a hash — stable across processes
/// (`DefaultHasher` is not: `RandomState`), so a retried spawn reuses the
/// same names.
fn roster_names(reference: &str, count: usize) -> Vec<&'static str> {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in reference.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (0..count)
        .map(|index| NAME_POOL[((hash + index as u64) % NAME_POOL.len() as u64) as usize])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_short_title_is_the_first_words_truncated() {
        assert_eq!(
            short_title_from("refresh token auth refactor"),
            "refresh token auth",
            "the first words, truncated"
        );
        assert_eq!(
            short_title_from("  spaced   title  "),
            "spaced title",
            "whitespace collapses"
        );
        assert_eq!(
            short_title_from("supercalifragilistic expialidocious antidisestablishmentarianism"),
            "supercalifragilistic exp",
            "the char cap cuts mid-word without a trailing space"
        );
        assert_eq!(short_title_from("a"), "a");
    }

    #[test]
    fn roster_names_come_from_the_pool_seeded_by_the_reference() {
        let names = roster_names("KB-3", 2);
        assert_eq!(names.len(), 2);
        for name in &names {
            assert!(NAME_POOL.contains(name), "{name} is not a pool name");
        }
        assert_eq!(
            names,
            roster_names("KB-3", 2),
            "the same reference always picks the same names"
        );
        assert_ne!(
            names,
            roster_names("KB-4", 2),
            "a different reference seeds a different pick"
        );
    }

    #[test]
    fn the_stage_map_covers_only_the_go_triggerable_stages() {
        assert_eq!(roster_key_for(Stage::Tasks), Some(RosterKey::Tasks));
        assert_eq!(roster_key_for(Stage::Review), Some(RosterKey::ExecuteReview));
        assert_eq!(roster_key_for(Stage::Test), Some(RosterKey::ExecuteTest));
        assert_eq!(
            roster_key_for(Stage::Brief),
            None,
            "the generation-gated stages are not wired"
        );
        assert_eq!(roster_key_for(Stage::Spec), None);
        assert_eq!(roster_key_for(Stage::Done), None);
    }
}
