//! Agent supervision service (task 4.5; D-part-3b): the R6–R8 slice of
//! agent-integration — the heartbeat writer (R6), the minute-granularity
//! supervisor sweep (R6), automatic stall recovery (R7), and pause/resume +
//! message injection (R8).
//!
//! This is a SEPARATE module from `agent_integration` (D-part-3a): R1–R4 are
//! the run LIFECYCLE (acceptance, roster, archival); R6–R8 are run SUPERVISION
//! (liveness, stall detection/recovery, run control). Both compose the same
//! Phase C repositories; events go exclusively through [`EventLogService`].
//!
//! Decisions taken in this part (each documented at its method or below):
//!
//! - **`now` injection, NO backfill** (reviewer C5d): the sweep entry point
//!   takes `now: SystemTime` and evaluates ONLY against it — missed minutes
//!   are never processed retroactively. A run silent across missed sweep
//!   windows is marked exactly once, at the first sweep after the timeout
//!   elapses (the Active → Stalled transition happens once; later passes see
//!   the run as Stalled, never Active). Tests simulate silence by passing
//!   timestamps; the scheduled command (`kanbyte:sweep`) passes the real now.
//!   All timestamps UTC.
//! - **Heartbeats are run state, NOT events** (history-and-event-log R1 does
//!   not list them): the heartbeat writer emits nothing per heartbeat. The
//!   single exception is the R7 nudge-response path — a STALLED run that
//!   heartbeats again has responded: the run resumes (Active) and the recovery
//!   is logged as resolved.
//! - **Recovery ledger**: every stall/recovery event's detail starts with the
//!   machine-readable prefix `run #{db_id}: `. The supervisor reconstructs a
//!   run's attempt history from the append-only event log — the only durable
//!   store (no attempt-counter column exists; the one pre-approved migration
//!   in this part adds `opencode_session_id` only).
//! - **Gated stops are NEVER recovered** (R7): before recovering, the run's
//!   ticket state is checked — `Pending` (awaiting the human green light) or
//!   `Done` (terminal) ⇒ recovery is skipped with a log line, NOT a recovery
//!   event.
//! - **Nudge → regenerate escalation**: the first recovery step on a stalled
//!   run nudges it (`SessionDriver::send_prompt` a recovery prompt); a run
//!   that remains unresponsive is regenerated as a fresh AgentRun carrying the
//!   ticket history (same ticket reference + role; a prompt seeded with the
//!   ticket's event history). The superseded run is marked `Completed` —
//!   "this attempt is over, superseded" — so the minute sweep neither
//!   re-detects nor re-recovers it (no runaway regeneration).
//! - **Recovery timing** (add-settings-page task 3.3: resolved per use through
//!   [`SettingsService`] — db override → env → default, so a timeout override
//!   takes effect on the next sweep without a restart): `heartbeat_timeout`
//!   (env `HEARTBEAT_TIMEOUT_SECONDS`, default 300s) is the detection
//!   threshold — silence beyond it marks an ACTIVE run stalled. `stall_timeout`
//!   (env `STALL_TIMEOUT_SECONDS`, default 600s) is the recovery grace — a
//!   stalled run becomes recoverable once its StallDetected event is at least
//!   that old.
//! - **Paused runs are excluded from the sweep** (status filter in
//!   `silent_active_runs`): a paused run is not silent-by-failure.
//! - **Resume re-stamps liveness** so a resumed run gets a fresh silence
//!   window (the heartbeat counter still counts agent heartbeats only).

use std::fmt;
use std::time::SystemTime;

use laravel::time::{ExactDuration, Timestamp};

use crate::application::event_log::EventLogService;
use crate::application::settings::SettingsService;
use crate::domain::{Actor, AgentRun, EventKind, Herdr, RunStatus, SessionDriver, SessionId, Ticket, TicketStatus};
use crate::infra::sqlite::runs::{AgentRunRepository, AgentRunView, NewAgentRun};
use crate::infra::sqlite::tickets::TicketRepository;

/// The prompt the supervisor nudges a stalled run with (R7: "nudge the agent
/// with a prompt").
fn nudge_prompt(run: &AgentRunView) -> String {
    format!(
        "KanByte supervisor: this run on ticket {} has stopped sending heartbeats. Resume the stage work and keep heartbeating; if you cannot continue, say why.",
        run.ticket_reference()
    )
}

/// The prompt a regenerated run's fresh session receives: it carries the
/// ticket history so the new attempt resumes with context (R7: "regenerate the
/// AgentRun carrying the ticket history").
fn regeneration_prompt(ticket_reference: &str, history: &str) -> String {
    if history.is_empty() {
        format!(
            "You are resuming ticket {ticket_reference} after a stalled run. Continue the stage work and keep heartbeating."
        )
    } else {
        format!(
            "You are resuming ticket {ticket_reference} after a stalled run. Ticket history so far:\n{history}\nContinue the stage work and keep heartbeating."
        )
    }
}

/// The ledger key prefix: every stall/recovery event for a run starts its
/// detail with `run #{db_id}: ` followed by the attempt token (`stalled`,
/// `nudge`, `regenerate`, `resolved`).
fn ledger_prefix(run_db_id: i64) -> String {
    format!("run #{run_db_id}: ")
}

/// One run's stall/recovery history, reconstructed from the append-only event
/// log (module docs: the ledger).
#[derive(Clone, Copy, Debug, Default)]
struct StallLedger {
    /// The FIRST StallDetected timestamp for the run — the recovery gate
    /// measures `stall_timeout` from here. (The event's append time is the
    /// real clock; the recovery pass compares its injected `now` against it —
    /// in production the two coincide, in tests `now` is fabricated.)
    stall_detected_at: Option<Timestamp>,
    /// Nudge attempts — delivered OR failed: escalation counts attempts, not
    /// delivery success (a failed nudge still consumed the run's first step;
    /// the next pass escalates to regeneration).
    nudges: usize,
    /// SUCCESSFUL regenerations only: a failed regeneration is logged but does
    /// NOT supersede the run (a later pass retries it).
    regenerations: usize,
}

/// What one recovery step did to one stalled run (the sweep command prints
/// these; tests assert them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryOutcome {
    /// The run's ticket is a GATED STOP — `Pending` (awaiting the human green
    /// light) or `Done` (terminal). Recovery NEVER applies to gated stops
    /// (R7); the skip is a log line, not a recovery event.
    GatedSkipped { ticket_reference: String },
    /// The run references no ticket row (a data inconsistency — tickets are
    /// never hard-deleted): recovery is skipped fail-closed.
    TicketMissing { run_db_id: i64 },
    /// The stall is younger than the configured stall timeout — recovery is
    /// not due yet.
    TooYoung { run_db_id: i64 },
    /// The run was already regenerated once — superseded; nothing more to do
    /// (the backstop guard against runaway regeneration).
    AlreadyRecovered { run_db_id: i64 },
    /// The nudge prompt was delivered to the run's session (first attempt).
    Nudged { run_db_id: i64 },
    /// Nudge delivery failed; the attempt is logged and the next pass
    /// escalates.
    NudgeFailed { run_db_id: i64, error: String },
    /// The unresponsive run was regenerated as a fresh AgentRun carrying the
    /// ticket history; the superseded run is Completed.
    Regenerated { run_db_id: i64, new_run_db_id: i64 },
    /// Regeneration failed; the attempt is logged and retried on a later pass.
    RegenerateFailed { run_db_id: i64, error: String },
}

impl fmt::Display for RecoveryOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GatedSkipped { ticket_reference } => {
                write!(f, "ticket {ticket_reference} is a gated stop — recovery skipped")
            }
            Self::TicketMissing { run_db_id } => write!(f, "run #{run_db_id} references no ticket — recovery skipped"),
            Self::TooYoung { run_db_id } => {
                write!(
                    f,
                    "run #{run_db_id}: stall younger than the stall timeout — recovery not due yet"
                )
            }
            Self::AlreadyRecovered { run_db_id } => {
                write!(f, "run #{run_db_id}: already regenerated once — superseded")
            }
            Self::Nudged { run_db_id } => write!(f, "run #{run_db_id}: nudged — recovery prompt sent"),
            Self::NudgeFailed { run_db_id, error } => write!(f, "run #{run_db_id}: nudge failed — {error}"),
            Self::Regenerated {
                run_db_id,
                new_run_db_id,
            } => {
                write!(
                    f,
                    "run #{run_db_id}: regenerated as run #{new_run_db_id} carrying the ticket history"
                )
            }
            Self::RegenerateFailed { run_db_id, error } => write!(f, "run #{run_db_id}: regeneration failed — {error}"),
        }
    }
}

fn status_word(status: RunStatus) -> &'static str {
    match status {
        RunStatus::Active => "active",
        RunStatus::Paused => "paused",
        RunStatus::Stalled => "stalled",
        RunStatus::Completed => "completed",
    }
}

/// The agent supervision service: heartbeat writing, the stall sweep, stall
/// recovery, pause/resume, and message injection. State changes go through the
/// Phase C repositories; events go exclusively through [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentSupervisorService {
    runs: AgentRunRepository,
    tickets: TicketRepository,
    events: EventLogService,
}

impl AgentSupervisorService {
    pub fn new() -> Self {
        Self::default()
    }

    /// R6 — the heartbeat writer: an ACTIVE run records a heartbeat by wrapping
    /// [`AgentRunRepository::record_heartbeat`] (counter bump + UTC wall-clock
    /// stamp). Heartbeats are run state, NOT events (R1 does not list them) —
    /// nothing is emitted per heartbeat.
    ///
    /// The one exception (R7 nudge-response handling): a STALLED run that
    /// heartbeats again has responded to the nudge — the run RESUMES
    /// (Stalled → Active) and the recovery is logged as resolved. Paused and
    /// Completed runs are refused (422): a paused run resumes through
    /// [`Self::resume_run`]; a completed run is over.
    pub async fn record_heartbeat(&self, run_db_id: i64, actor: Actor) -> laravel::Result<AgentRunView> {
        let run = self.find_run(run_db_id).await?;
        match run.status() {
            RunStatus::Stalled => {
                self.runs.set_status(run_db_id, RunStatus::Active).await?;
                let run = self.runs.record_heartbeat(run_db_id).await?;
                self.events
                    .record(
                        run.ticket_reference(),
                        EventKind::StallRecoveryAttempted,
                        actor,
                        format!(
                            "run #{}: resolved — resumed heartbeating after recovery; the run continues",
                            run.db_id
                        ),
                    )
                    .await?;
                Ok(run)
            }
            RunStatus::Paused => Err(laravel::abort_with(
                422,
                format!("run #{run_db_id} is paused — resume it before heartbeating"),
            )),
            RunStatus::Completed => Err(laravel::abort_with(
                422,
                format!("run #{run_db_id} is completed — it no longer executes"),
            )),
            RunStatus::Active => Ok(self.runs.record_heartbeat(run_db_id).await?),
        }
    }

    /// R6 — the supervisor sweep's detection pass: marks every ACTIVE run
    /// silent beyond the `heartbeat_timeout_seconds` setting (resolved per use
    /// — task 3.3: db → env → default) as STALLED and logs one
    /// [`EventKind::StallDetected`] event per run — the stall surfaced on the
    /// card's history. The stalled state is queryable through
    /// [`AgentRunRepository::by_status`]. Paused runs are excluded by the
    /// status filter (a paused run is not silent-by-failure).
    ///
    /// NO BACKFILL (reviewer C5d): evaluation happens ONLY against the
    /// injected `now` — missed minutes are never processed retroactively. A
    /// run silent across missed sweep windows is marked exactly once, at the
    /// first sweep after the timeout elapses: the Active → Stalled transition
    /// happens once, and later passes see the run as Stalled, never Active.
    ///
    /// `now` is injected so tests simulate silence without sleeping; the
    /// scheduled command (`kanbyte:sweep`) passes the real now. All timestamps
    /// UTC. Returns the runs newly marked stalled.
    pub async fn sweep_stalls(&self, now: SystemTime, actor: Actor) -> laravel::Result<Vec<AgentRunView>> {
        let heartbeat_timeout = ExactDuration::from(SettingsService::new().heartbeat_timeout().await?);
        let cutoff = Timestamp::try_from(now.checked_sub(*heartbeat_timeout).unwrap_or(SystemTime::UNIX_EPOCH))
            .map_err(|error| laravel::abort_with(500, format!("invalid sweep time: {error}")))?;

        let mut stalled = Vec::new();
        for run in self.runs.silent_active_runs(cutoff).await? {
            // Silence is measured from the run's liveness reference: its last
            // heartbeat, or its creation for a run that never heartbeated.
            let liveness = SystemTime::try_from(run.last_heartbeat_at.unwrap_or(run.created_at))
                .map_err(|error| laravel::abort_with(500, format!("invalid liveness stamp: {error}")))?;
            let silence = ExactDuration::from(now.duration_since(liveness).unwrap_or_default());

            let run = self.runs.set_status(run.db_id, RunStatus::Stalled).await?;
            self.events
                .record(
                    run.ticket_reference(),
                    EventKind::StallDetected,
                    actor,
                    format!(
                        "run #{}: stalled — {} silent (> {heartbeat_timeout}); marked stalled",
                        run.db_id, silence
                    ),
                )
                .await?;
            stalled.push(run);
        }
        Ok(stalled)
    }

    /// Read-only query backing the board's F9 stall badge (Phase F-2): every
    /// run the sweep has marked STALLED. Derived display state — the stall is
    /// NOT a new endpoint (parity matrix, F9 row): the sweep marks Active →
    /// Stalled once, a heartbeat resumes the run, and the badge reads this
    /// list. Additive read method — it changes no existing behavior.
    pub async fn stalled_runs(&self) -> laravel::Result<Vec<AgentRunView>> {
        self.runs.by_status(RunStatus::Stalled).await
    }

    /// R7 — the recovery pass: one recovery step per STALLED run. Gated stops
    /// are skipped, the first eligible attempt nudges, sustained
    /// unresponsiveness regenerates. Every attempt is logged
    /// ([`EventKind::StallRecoveryAttempted`] with attempt kind + outcome).
    /// Returns one outcome per stalled run (the sweep command prints them).
    ///
    /// The herdr port rides the regeneration leg (add-session-recovery D5):
    /// a regenerated run's tab restores in the ticket's workspace — automatic
    /// recovery is as visible as manual. The port carries `+ Send` because the
    /// sweep handler's future must be `Send` (the Go path's bound).
    pub async fn recover_stalled_runs<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        now: SystemTime,
        actor: Actor,
    ) -> laravel::Result<Vec<RecoveryOutcome>> {
        let mut outcomes = Vec::new();
        for run in self.runs.by_status(RunStatus::Stalled).await? {
            outcomes.push(self.recover_stalled_run(driver, herdr, run.db_id, now, actor).await?);
        }
        Ok(outcomes)
    }

    /// R7 — one recovery step on a single stalled run (public for per-run
    /// tests and future targeted recovery):
    ///
    /// 1. **Gated stops are never recovered**: the run's ticket must not be
    ///    `Pending` (awaiting green light) or `Done` (terminal) — the skip is
    ///    a log line, NOT a recovery event.
    /// 2. **Recovery is due** once the run's StallDetected event is at least
    ///    the `stall_timeout_seconds` setting old (resolved per use — task
    ///    3.3; a stalled run with no detection event — legacy data — is
    ///    recovered fail-safe).
    /// 3. **Escalation**: the first attempt nudges the run's session
    ///    (`send_prompt`); a run already nudged and still stalled regenerates
    ///    as a fresh AgentRun carrying the ticket history. A run with no
    ///    OpenCode session id (pre-D-part-3b) cannot be nudged — it
    ///    regenerates directly. A run already regenerated once is superseded
    ///    (the `AlreadyRecovered` backstop against runaway regeneration).
    pub async fn recover_stalled_run<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        run_db_id: i64,
        now: SystemTime,
        actor: Actor,
    ) -> laravel::Result<RecoveryOutcome> {
        let run = self.find_run(run_db_id).await?;
        if run.status() != RunStatus::Stalled {
            return Err(laravel::abort_with(
                422,
                format!(
                    "run #{run_db_id} is {} — recovery applies to stalled runs only",
                    status_word(run.status())
                ),
            ));
        }

        // Gated stops are NEVER recovered (R7): the run's ticket state decides.
        let Some(ticket) = self.tickets.find_by_reference(run.ticket_reference()).await? else {
            tracing::warn!(
                run = run_db_id,
                "stalled run references a missing ticket — recovery skipped"
            );
            return Ok(RecoveryOutcome::TicketMissing { run_db_id });
        };
        if matches!(ticket.status(), TicketStatus::Pending | TicketStatus::Done) {
            // Pending awaits the human green light; Done is terminal. Neither
            // is a failure to recover — a distinct log line, NOT an event.
            tracing::info!(
                run = run_db_id,
                ticket = %ticket.reference(),
                status = ?ticket.status(),
                "gated stop — stall recovery skipped"
            );
            return Ok(RecoveryOutcome::GatedSkipped {
                ticket_reference: ticket.reference().to_string(),
            });
        }

        // Recovery timing: the stall must be at least `stall_timeout` old
        // (resolved per use — task 3.3).
        let ledger = self.ledger_for(&run).await?;
        let stall_timeout = ExactDuration::from(SettingsService::new().stall_timeout().await?);
        if let Some(detected_at) = ledger.stall_detected_at {
            let detected = SystemTime::try_from(detected_at)
                .map_err(|error| laravel::abort_with(500, format!("invalid detection stamp: {error}")))?;
            if now.duration_since(detected).unwrap_or_default() < *stall_timeout {
                return Ok(RecoveryOutcome::TooYoung { run_db_id });
            }
        } else {
            tracing::warn!(
                run = run_db_id,
                "stalled run has no StallDetected event — recovering fail-safe"
            );
        }

        // Escalation guard: a run already regenerated once is superseded.
        if ledger.regenerations > 0 {
            return Ok(RecoveryOutcome::AlreadyRecovered { run_db_id });
        }

        // First attempt: nudge the run's session.
        if ledger.nudges == 0 {
            if let Some(session_id) = run.opencode_session_id.as_deref() {
                return match driver
                    .send_prompt(&SessionId::new(session_id), &nudge_prompt(&run))
                    .await
                {
                    Ok(()) => {
                        self.events
                            .record(
                                run.ticket_reference(),
                                EventKind::StallRecoveryAttempted,
                                actor,
                                format!("run #{run_db_id}: nudge — recovery prompt sent"),
                            )
                            .await?;
                        Ok(RecoveryOutcome::Nudged { run_db_id })
                    }
                    Err(error) => {
                        self.events
                            .record(
                                run.ticket_reference(),
                                EventKind::StallRecoveryAttempted,
                                actor,
                                format!("run #{run_db_id}: nudge — failed: {error}"),
                            )
                            .await?;
                        Ok(RecoveryOutcome::NudgeFailed {
                            run_db_id,
                            error: error.to_string(),
                        })
                    }
                };
            }
            tracing::info!(
                run = run_db_id,
                "run has no OpenCode session — nudge impossible, regenerating"
            );
        }

        // Sustained unresponsiveness (or an impossible nudge): regenerate a
        // fresh AgentRun carrying the ticket history. Every attempt is logged.
        match self.create_regenerated_run(driver, herdr, &run).await {
            Ok(new_run) => {
                self.events
                    .record(
                        run.ticket_reference(),
                        EventKind::StallRecoveryAttempted,
                        actor,
                        format!(
                            "run #{run_db_id}: regenerate — new run #{} carries the ticket history",
                            new_run.db_id
                        ),
                    )
                    .await?;
                // The superseded run's attempt is over: Completed keeps the
                // minute sweep from recovering it again (module docs).
                self.runs.set_status(run_db_id, RunStatus::Completed).await?;
                Ok(RecoveryOutcome::Regenerated {
                    run_db_id,
                    new_run_db_id: new_run.db_id,
                })
            }
            Err(error) => {
                self.events
                    .record(
                        run.ticket_reference(),
                        EventKind::StallRecoveryAttempted,
                        actor,
                        format!("run #{run_db_id}: regenerate — failed: {error}"),
                    )
                    .await?;
                Ok(RecoveryOutcome::RegenerateFailed { run_db_id, error })
            }
        }
    }

    /// R8 — pause: an ACTIVE run pauses (Paused + [`EventKind::Paused`] event
    /// with the caller's actor). Paused runs are excluded from the stall sweep
    /// — a paused run is not silent-by-failure. Only an Active run pauses
    /// (422 otherwise): a Paused run is already paused, a Stalled run is under
    /// recovery supervision, a Completed run is over.
    pub async fn pause_run(&self, run_db_id: i64, actor: Actor) -> laravel::Result<AgentRunView> {
        let run = self.find_run(run_db_id).await?;
        if run.status() != RunStatus::Active {
            return Err(laravel::abort_with(
                422,
                format!(
                    "run #{run_db_id} is {} — only an active run pauses",
                    status_word(run.status())
                ),
            ));
        }
        let run = self.runs.set_status(run_db_id, RunStatus::Paused).await?;
        self.events
            .record(
                run.ticket_reference(),
                EventKind::Paused,
                actor,
                format!("{} paused", run.session_name()),
            )
            .await?;
        Ok(run)
    }

    /// R8 — resume: a PAUSED run resumes (Active + [`EventKind::Resumed`]).
    /// Liveness is re-stamped on resume so the run gets a fresh silence
    /// window — a resumed run is not instantly re-stalled by a stale heartbeat
    /// (the heartbeat counter still counts agent heartbeats only). Only a
    /// Paused run resumes (422 otherwise); a stalled run resumes through the
    /// heartbeat path (nudge response) or recovery instead.
    pub async fn resume_run(&self, run_db_id: i64, actor: Actor) -> laravel::Result<AgentRunView> {
        let run = self.find_run(run_db_id).await?;
        if run.status() != RunStatus::Paused {
            return Err(laravel::abort_with(
                422,
                format!(
                    "run #{run_db_id} is {} — only a paused run resumes",
                    status_word(run.status())
                ),
            ));
        }
        self.runs.set_status(run_db_id, RunStatus::Active).await?;
        let run = self.runs.stamp_liveness(run_db_id).await?;
        self.events
            .record(
                run.ticket_reference(),
                EventKind::Resumed,
                actor,
                format!("{} resumed", run.session_name()),
            )
            .await?;
        Ok(run)
    }

    /// R8 — message injection: a typed message is delivered to the executing
    /// agent's session (`SessionDriver::send_prompt`, targeted by the run's
    /// persisted OpenCode session id) and logged as
    /// [`EventKind::MessageInjected`] with the caller's actor. Only an ACTIVE
    /// (executing) run injects (422 otherwise), and the run must carry its
    /// session id (422 without one — pre-D-part-3b runs have none).
    pub async fn inject_message<D: SessionDriver>(
        &self,
        driver: &mut D,
        run_db_id: i64,
        message: &str,
        actor: Actor,
    ) -> laravel::Result<AgentRunView> {
        let run = self.find_run(run_db_id).await?;
        if run.status() != RunStatus::Active {
            return Err(laravel::abort_with(
                422,
                format!(
                    "run #{run_db_id} is {} — messages target the executing agent's session",
                    status_word(run.status())
                ),
            ));
        }
        let Some(session_id) = run.opencode_session_id.as_deref() else {
            return Err(laravel::abort_with(
                422,
                format!("run #{run_db_id} carries no OpenCode session — nothing to inject into"),
            ));
        };
        driver
            .send_prompt(&SessionId::new(session_id), message)
            .await
            .map_err(|error| laravel::abort_with(502, format!("message injection failed: {error}")))?;
        self.events
            .record(
                run.ticket_reference(),
                EventKind::MessageInjected,
                actor,
                format!("message injected into {}: {message}", run.session_name()),
            )
            .await?;
        Ok(run)
    }

    /// One run's stall/recovery ledger, reconstructed from the append-only
    /// event log (module docs: the ledger key is the `run #{db_id}: ` detail
    /// prefix; events are per-ticket, the prefix disambiguates runs).
    async fn ledger_for(&self, run: &AgentRunView) -> laravel::Result<StallLedger> {
        let prefix = ledger_prefix(run.db_id);
        let mut ledger = StallLedger::default();
        for event in self.events.events_for(run.ticket_reference()).await? {
            let kind = match event.event_kind() {
                Some(kind) => kind,
                None => continue,
            };
            if !matches!(kind, EventKind::StallDetected | EventKind::StallRecoveryAttempted) {
                continue;
            }
            let Some(rest) = event.detail.strip_prefix(&prefix) else {
                continue;
            };
            let token = rest.split_whitespace().next().unwrap_or_default();
            match (kind, token) {
                (EventKind::StallDetected, "stalled") => {
                    ledger.stall_detected_at.get_or_insert(event.occurred_at);
                }
                (EventKind::StallRecoveryAttempted, "nudge") => ledger.nudges += 1,
                (EventKind::StallRecoveryAttempted, "regenerate") => {
                    // Only a SUCCESSFUL regeneration supersedes the run: the
                    // detail reads `regenerate — new run #N ...`; a failure
                    // reads `regenerate — failed: ...` and is retried later.
                    if rest.starts_with("regenerate — new run") {
                        ledger.regenerations += 1;
                    }
                }
                // `resolved` and unknown tokens carry no escalation state.
                _ => {}
            }
        }
        Ok(ledger)
    }

    /// Creates the fresh AgentRun a stalled run is regenerated into: a new
    /// OpenCode session (its id persisted — the new run is immediately
    /// supervisable), prompted with the ticket history, carrying the same
    /// ticket reference and role (the pairing record — "carrying the ticket
    /// history" is the shared ticket + event history). No artifacts or tickets
    /// are created: regeneration duplicates nothing but the run (R7
    /// idempotency).
    ///
    /// The herdr tab restoration rides here too (add-session-recovery D5):
    /// the new run's tab opens in the ticket's workspace bound to its new
    /// session — automatic recovery becomes as visible and recoverable as
    /// manual. Fail-soft: the [`Herdr`] port is infallible (the real adapter
    /// degrades to a synthetic handle and warns), and a failure to RECORD the
    /// tab is warned, never propagated — a tab failure never fails the
    /// regeneration. The session-restart endpoint
    /// ([`SessionRecoveryService`](crate::application::session_recovery))
    /// reuses this method — the one regeneration pattern, both doors.
    pub async fn create_regenerated_run<D: SessionDriver>(
        &self,
        driver: &mut D,
        herdr: &mut (dyn Herdr + Send),
        run: &AgentRunView,
    ) -> Result<AgentRunView, String> {
        let title = format!("{} (regenerated)", run.session_name());
        let session = driver.create_session(&title).await.map_err(|error| error.to_string())?;
        let history = self
            .ticket_history(run.ticket_reference())
            .await
            .map_err(|error| error.to_string())?;
        driver
            .send_prompt(&session, &regeneration_prompt(run.ticket_reference(), &history))
            .await
            .map_err(|error| error.to_string())?;
        let new_run = self
            .runs
            .create(NewAgentRun {
                ticket_reference: run.ticket_reference().to_string(),
                role: run.role(),
                session_name: run.session_name().to_string(),
                opencode_session_id: Some(session.as_str().to_string()),
            })
            .await
            .map_err(|error| error.to_string())?;

        // D5 — the tab restoration: the ticket's workspace, a tab bound to
        // the NEW session under the run's session name (the herdr label —
        // labels are not keys; a restart may leave two tabs carrying the same
        // one), attached to the new run.
        let workspace = herdr.ensure_workspace(run.ticket_reference());
        let session_id = new_run
            .opencode_session_id
            .as_deref()
            .unwrap_or(session.as_str())
            .to_string();
        let tab = herdr.open_tab_in_workspace(workspace, &new_run.session_name, &session_id);
        // The ATTACHED view rides back to the caller (the response's tab
        // presence reads it); the only fallible step of the restoration is
        // warned, never propagated — a tab failure never fails the
        // regeneration (the unattached view stands).
        let new_run = match self.runs.attach_herdr_tab(new_run.db_id, tab).await {
            Ok(attached) => attached,
            Err(error) => {
                tracing::warn!(
                    run = new_run.db_id,
                    "the regenerated run's herdr tab could not be recorded — the regeneration stands: {error}"
                );
                new_run
            }
        };
        Ok(new_run)
    }

    /// The ticket's event history as prompt lines — what a regenerated run
    /// carries forward.
    async fn ticket_history(&self, ticket_reference: &str) -> laravel::Result<String> {
        let events = self.events.events_for(ticket_reference).await?;
        Ok(events
            .iter()
            .map(|event| format!("- {}: {}", event.kind, event.detail))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    async fn find_run(&self, run_db_id: i64) -> laravel::Result<AgentRunView> {
        self.runs
            .find(run_db_id)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("agent run {run_db_id} does not exist")))
    }
}
