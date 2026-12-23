//! Phase D gate — D-part-3b agent supervision (task 4.5) tests for R6–R8.
//!
//! The supervisor service composes the Phase C repositories and drives
//! OpenCode sessions through the domain [`SessionDriver`] port; these tests
//! pass FAKE adapters (the B8 swap pattern) and a recording herdr, on the
//! isolated test database. The sweep and recovery entry points take an
//! injected `now: SystemTime`, so silence is simulated by passing timestamps
//! — no test ever sleeps. Timeouts resolve through the settings service
//! (defaults: 300s detection / 600s recovery) and are READ through it here,
//! so the tests stay correct if the defaults change.

use std::time::{Duration, SystemTime};

use laravel::Application;

use app::application::agent_integration::{AgentIntegrationService, RosterSpawn};
use app::application::agent_supervisor::{AgentSupervisorService, RecoveryOutcome};
use app::application::event_log::EventLogService;
use app::domain::{
    Actor, EventKind, Herdr, HerdrTabId, HerdrWorkspaceId, RosterKey, RunStatus, SessionDriver, SessionDriverError,
    SessionId, Stage, ThinkingLevel, owning_session_name,
};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::models::Artifact;

/// Recording [`SessionDriver`] fake: stands in for the real reqwest adapter
/// and proves what the service drove (the B8 pattern).
#[derive(Default)]
struct RecordingDriver {
    created: Vec<String>,
    prompted: Vec<(String, String)>,
    next_id: u32,
}

impl SessionDriver for RecordingDriver {
    async fn create_session(&mut self, title: &str) -> Result<SessionId, SessionDriverError> {
        self.created.push(title.to_string());
        Ok(self.next_id())
    }

    async fn rename_session(&mut self, _session: &SessionId, _title: &str) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn send_prompt(&mut self, session: &SessionId, prompt: &str) -> Result<(), SessionDriverError> {
        self.prompted.push((session.as_str().to_string(), prompt.to_string()));
        Ok(())
    }

    async fn archive_session(&mut self, _session: &SessionId) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn session_available(&mut self, _session: &SessionId) -> bool {
        true
    }

    async fn spawn_sub_agent(
        &mut self,
        _parent: &SessionId,
        title: &str,
        _thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        self.created.push(title.to_string());
        Ok(self.next_id())
    }
}

impl RecordingDriver {
    fn next_id(&mut self) -> SessionId {
        self.next_id += 1;
        SessionId::new(format!("ses_{}", self.next_id))
    }
}

/// A driver whose every call fails: proves failed attempts are logged and
/// escalation still happens (the supervisor never guesses a delivery).
struct FailingDriver;

impl SessionDriver for FailingDriver {
    async fn create_session(&mut self, _title: &str) -> Result<SessionId, SessionDriverError> {
        Err(SessionDriverError::Unreachable("test: server down".to_string()))
    }

    async fn rename_session(&mut self, _session: &SessionId, _title: &str) -> Result<(), SessionDriverError> {
        Err(SessionDriverError::Unreachable("test: server down".to_string()))
    }

    async fn send_prompt(&mut self, _session: &SessionId, _prompt: &str) -> Result<(), SessionDriverError> {
        Err(SessionDriverError::Unreachable("test: server down".to_string()))
    }

    async fn archive_session(&mut self, _session: &SessionId) -> Result<(), SessionDriverError> {
        Err(SessionDriverError::Unreachable("test: server down".to_string()))
    }

    async fn session_available(&mut self, _session: &SessionId) -> bool {
        false
    }

    async fn spawn_sub_agent(
        &mut self,
        _parent: &SessionId,
        _title: &str,
        _thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        Err(SessionDriverError::Unreachable("test: server down".to_string()))
    }
}

/// Recording [`Herdr`] fake (mirrors tests/agent_integration.rs).
#[derive(Default)]
struct RecordingHerdr {
    opened: Vec<String>,
    opened_ids: Vec<String>,
    /// The workspace handles the tabs opened in (add-session-recovery D5:
    /// the regenerated run's tab lands in the TICKET's workspace).
    opened_in: Vec<HerdrWorkspaceId>,
    /// Every `ensure_workspace` reference, in call order.
    ensured: Vec<String>,
    closed: Vec<HerdrTabId>,
    closed_workspaces: Vec<String>,
    archived: Vec<String>,
    next_tab_id: u64,
}

impl Herdr for RecordingHerdr {
    fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId {
        self.ensured.push(ticket_ref.to_string());
        HerdrWorkspaceId::new(1)
    }

    fn open_tab_in_workspace(
        &mut self,
        workspace: HerdrWorkspaceId,
        session_name: &str,
        session_id: &str,
    ) -> HerdrTabId {
        self.opened_in.push(workspace);
        self.opened.push(session_name.to_string());
        self.opened_ids.push(session_id.to_string());
        let tab = HerdrTabId::new(self.next_tab_id);
        self.next_tab_id += 1;
        tab
    }

    fn close_tab(&mut self, tab: HerdrTabId) {
        self.closed.push(tab);
    }

    fn close_workspace(&mut self, ticket_ref: &str) {
        self.closed_workspaces.push(ticket_ref.to_string());
    }

    fn archive_session(&mut self, session_name: &str) {
        self.archived.push(session_name.to_string());
    }
}

/// A degraded-workspace fake (the add-herdr-ticket-workspaces fail-soft
/// double, reused by add-session-recovery D5): `ensure_workspace` always
/// answers the adapter's synthetic (unregistered) handle — the create-failure
/// rung — while tabs still open. The regeneration must treat workspace
/// acquisition as degradable: it stands, the tab opens in the default
/// workspace.
#[derive(Default)]
struct DegradedWorkspaceHerdr {
    opened: Vec<String>,
    next_tab_id: u64,
}

impl Herdr for DegradedWorkspaceHerdr {
    fn ensure_workspace(&mut self, _ticket_ref: &str) -> HerdrWorkspaceId {
        HerdrWorkspaceId::new(0) // synthetic — never registered
    }

    fn open_tab_in_workspace(
        &mut self,
        _workspace: HerdrWorkspaceId,
        session_name: &str,
        _session_id: &str,
    ) -> HerdrTabId {
        self.opened.push(session_name.to_string());
        let tab = HerdrTabId::new(self.next_tab_id);
        self.next_tab_id += 1;
        tab
    }

    fn close_tab(&mut self, _tab: HerdrTabId) {}

    fn close_workspace(&mut self, _ticket_ref: &str) {}

    fn archive_session(&mut self, _session_name: &str) {}
}

/// The configured supervisor timeouts (detection, recovery), resolved through
/// the settings service (kanbyte.env → default, add-file-driven-config D4 —
/// the config-section read retired with the settings env tier) so the tests
/// track the shipped defaults.
async fn timeouts() -> (Duration, Duration) {
    let settings = app::application::settings::SettingsService::new();
    let heartbeat = settings.heartbeat_timeout().await.unwrap_or(Duration::from_secs(300));
    let stall = settings.stall_timeout().await.unwrap_or(Duration::from_secs(600));
    (heartbeat, stall)
}

/// A fabricated `now` offset into the future: tests simulate silence and
/// elapsed stall age by injection, never by sleeping.
fn future(offset: Duration) -> SystemTime {
    SystemTime::now() + offset
}

/// An owning run for a ticket, with its OpenCode session id persisted.
async fn owning_run(
    runs: AgentRunRepository,
    ticket_reference: &str,
    session: &str,
) -> app::infra::sqlite::runs::AgentRunView {
    runs.create(NewAgentRun {
        ticket_reference: ticket_reference.to_string(),
        role: None,
        session_name: owning_session_name(ticket_reference),
        opencode_session_id: Some(session.to_string()),
    })
    .await
    .unwrap()
}

/// R6 — the heartbeat writer: an active run's heartbeat bumps the counter and
/// stamps wall-clock liveness. Heartbeats are run state, NOT events (R1 does
/// not list them) — nothing is emitted.
#[laravel::test]
async fn heartbeat_writing_updates_the_counter_and_stamp_without_events(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let run = owning_run(runs, "KB-9", "ses_hb").await;
    assert_eq!(run.heartbeat_count, 0);
    assert!(run.last_heartbeat_at.is_none());

    let run = supervisor
        .record_heartbeat(run.db_id, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(run.heartbeat_count, 1);
    assert!(run.last_heartbeat_at.is_some(), "heartbeats stamp wall-clock liveness");
    let run = supervisor
        .record_heartbeat(run.db_id, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(run.heartbeat_count, 2);

    assert_eq!(
        events.events_for("KB-9").await.unwrap().len(),
        0,
        "a heartbeat is not an event"
    );
}

/// R7 — nudge-response handling: a STALLED run that heartbeats again has
/// responded — the run resumes (Active) and the recovery is logged as
/// resolved. Paused and Completed runs refuse heartbeats (422).
#[laravel::test]
async fn a_stalled_run_that_heartbeats_again_resumes_and_logs_the_resolution(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let run = owning_run(runs, "KB-9", "ses_resume").await;
    runs.set_status(run.db_id, RunStatus::Stalled).await.unwrap();

    let run = supervisor
        .record_heartbeat(run.db_id, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(run.status, RunStatus::Active, "the nudge response resumes the run");
    assert_eq!(run.heartbeat_count, 1);

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::StallRecoveryAttempted));
    assert!(recorded[0].detail.contains("resolved"));

    // A paused run resumes through resume_run, not through heartbeats.
    let paused = owning_run(runs, "KB-10", "ses_paused_hb").await;
    runs.set_status(paused.db_id, RunStatus::Paused).await.unwrap();
    assert_eq!(
        supervisor
            .record_heartbeat(paused.db_id, Actor::Auto)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422
    );
    // A completed run is over.
    let completed = owning_run(runs, "KB-11", "ses_completed_hb").await;
    runs.set_status(completed.db_id, RunStatus::Completed).await.unwrap();
    assert_eq!(
        supervisor
            .record_heartbeat(completed.db_id, Actor::Auto)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422
    );
    assert_eq!(runs.find(paused.db_id).await.unwrap().unwrap().heartbeat_count, 0);
}

/// R6 — the sweep marks an ACTIVE run silent beyond the heartbeat timeout
/// Stalled and surfaces the stall on the card's history (StallDetected with
/// the actor channel).
#[laravel::test]
async fn the_sweep_marks_a_silent_active_run_stalled_and_surfaces_the_stall(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let (heartbeat_timeout, _) = timeouts().await;
    let run = owning_run(runs, "KB-9", "ses_sweep").await;

    // The run went silent long ago; the sweep evaluates against the injected now.
    let stalled = supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();
    assert_eq!(stalled.len(), 1);
    assert_eq!(stalled[0].db_id, run.db_id);
    assert_eq!(runs.find(run.db_id).await.unwrap().unwrap().status, RunStatus::Stalled);

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::StallDetected));
    assert_eq!(recorded[0].actor_channel(), Some(Actor::Auto));
    assert!(
        recorded[0].detail.contains("stalled"),
        "the stall is surfaced on the card"
    );
}

/// R6 — PAUSED runs are excluded from the sweep: a paused run is not
/// silent-by-failure.
#[laravel::test]
async fn the_sweep_excludes_paused_runs(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let (heartbeat_timeout, _) = timeouts().await;
    let run = owning_run(runs, "KB-9", "ses_paused_sweep").await;
    runs.set_status(run.db_id, RunStatus::Paused).await.unwrap();

    let stalled = supervisor
        .sweep_stalls(future(heartbeat_timeout * 10), Actor::Auto)
        .await
        .unwrap();
    assert!(stalled.is_empty(), "a paused run is not silent-by-failure");
    assert_eq!(runs.find(run.db_id).await.unwrap().unwrap().status, RunStatus::Paused);
    assert_eq!(events.events_for("KB-9").await.unwrap().len(), 0);
}

/// R6 — NO BACKFILL (reviewer C5d): a run silent across many missed sweep
/// minutes is marked exactly ONCE, at the first sweep after the timeout
/// elapses; later sweeps never replay the missed minutes.
#[laravel::test]
async fn the_sweep_never_backfills_missed_minutes(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let (heartbeat_timeout, _) = timeouts().await;
    let run = owning_run(runs, "KB-9", "ses_backfill").await;

    // The run went silent across many missed minutes (downtime); the first
    // sweep after the outage marks it once.
    let far = future(heartbeat_timeout * 20);
    let stalled = supervisor.sweep_stalls(far, Actor::Auto).await.unwrap();
    assert_eq!(stalled.len(), 1);
    assert_eq!(stalled[0].db_id, run.db_id);

    // Later sweeps do not replay it: the run is Stalled, never Active again.
    let again = supervisor
        .sweep_stalls(far + Duration::from_secs(300), Actor::Auto)
        .await
        .unwrap();
    assert!(again.is_empty());

    let detected = events
        .events_for("KB-9")
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.event_kind() == Some(EventKind::StallDetected))
        .count();
    assert_eq!(detected, 1, "a missed minute is never processed retroactively");
}

/// R6 — a run heartbeating within the timeout is left Active; a run that
/// never heartbeated is measured from its creation.
#[laravel::test]
async fn silence_is_measured_from_the_last_heartbeat_or_creation(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let runs = AgentRunRepository;
    let (heartbeat_timeout, _) = timeouts().await;

    // Never heartbeated, fresh: not silent yet.
    let fresh = owning_run(runs, "KB-10", "ses_fresh").await;
    assert!(
        supervisor
            .sweep_stalls(SystemTime::now(), Actor::Auto)
            .await
            .unwrap()
            .is_empty()
    );

    // Never heartbeated, past the timeout: silent since creation → stalled.
    let stalled = supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();
    assert_eq!(stalled.len(), 1);
    assert_eq!(stalled[0].db_id, fresh.db_id);

    // Heartbeating within the timeout: not silent.
    let beating = owning_run(runs, "KB-9", "ses_beating").await;
    supervisor
        .record_heartbeat(beating.db_id, Actor::KanByteAgent)
        .await
        .unwrap();
    assert!(
        supervisor
            .sweep_stalls(future(Duration::from_secs(30)), Actor::Auto)
            .await
            .unwrap()
            .is_empty()
    );
}

/// R7 — recovery nudges a stalled run: `send_prompt` carries the recovery
/// prompt to the run's session, and the attempt is logged. Recovery is due
/// only once the stall is at least `stall_timeout` old.
#[laravel::test]
async fn recovery_nudges_a_stalled_run_and_logs_the_attempt(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    let run = owning_run(runs, &ticket.reference, "ses_nudge").await;

    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();

    // Too young: the stall is younger than the stall timeout — no attempt yet.
    let outcomes = supervisor
        .recover_stalled_runs(&mut driver, &mut herdr, future(Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();
    assert_eq!(outcomes, [RecoveryOutcome::TooYoung { run_db_id: run.db_id }]);
    assert!(driver.prompted.is_empty(), "recovery is not due yet");

    // Due: the nudge goes to the run's session and the attempt is logged.
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(outcomes, [RecoveryOutcome::Nudged { run_db_id: run.db_id }]);
    assert_eq!(driver.prompted.len(), 1);
    assert_eq!(driver.prompted[0].0, "ses_nudge");
    assert!(
        driver.prompted[0].1.contains("heartbeat"),
        "the nudge is a recovery prompt"
    );

    let attempts: Vec<_> = events
        .events_for(&ticket.reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.event_kind() == Some(EventKind::StallRecoveryAttempted))
        .collect();
    assert_eq!(attempts.len(), 1);
    assert!(attempts[0].detail.contains("nudge"));
}

/// R7 — gated stops are NEVER recovered: a run whose ticket is Pending
/// (awaiting the human green light) or Done (terminal) is skipped with no
/// prompt, no new run, and NO recovery event.
#[laravel::test]
async fn gated_stops_are_never_recovered(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    // Created tickets default to Pending — the awaiting-green-light gate.
    let pending = tickets
        .create(NewTicket {
            title: "waiting for green light".to_string(),
            description: String::new(),
            stage: Stage::Brief,
            tags: vec![],
        })
        .await
        .unwrap();
    let done = tickets
        .create(NewTicket {
            title: "finished".to_string(),
            description: String::new(),
            stage: Stage::Done,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&done.reference, app::domain::TicketStatus::Done)
        .await
        .unwrap();

    let pending_run = owning_run(runs, &pending.reference, "ses_gated_pending").await;
    let done_run = owning_run(runs, &done.reference, "ses_gated_done").await;

    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();

    assert_eq!(outcomes.len(), 2);
    assert!(
        outcomes
            .iter()
            .all(|outcome| matches!(outcome, RecoveryOutcome::GatedSkipped { .. })),
        "gated stops are skipped, not recovered"
    );
    assert!(driver.prompted.is_empty(), "a gated stop is never nudged");
    assert!(driver.created.is_empty(), "a gated stop is never regenerated");
    assert!(
        !events
            .events_for(&pending.reference)
            .await
            .unwrap()
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StallRecoveryAttempted))
    );
    assert!(
        !events
            .events_for(&done.reference)
            .await
            .unwrap()
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StallRecoveryAttempted))
    );
    assert_eq!(
        runs.find(pending_run.db_id).await.unwrap().unwrap().status,
        RunStatus::Stalled
    );
    assert_eq!(
        runs.find(done_run.db_id).await.unwrap().unwrap().status,
        RunStatus::Stalled
    );
}

/// R7 — a nudged run that remains unresponsive is REGENERATED: a fresh
/// AgentRun carrying the ticket history (same ticket reference, fresh session,
/// prompted with the event history), the superseded run Completed, and NO
/// duplicate artifacts or tickets.
#[laravel::test]
async fn an_unresponsive_run_is_regenerated_carrying_history_without_duplicates(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let artifacts = ArtifactRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    // An artifact already exists for the ticket — regeneration must not duplicate it.
    artifacts.create(&ticket.reference, Stage::Spec).await.unwrap();
    let artifacts_before = Artifact::query().count().await.unwrap();
    let tickets_before = tickets.all().await.unwrap().len();

    let run = owning_run(runs, &ticket.reference, "ses_old").await;
    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();

    // Pass 1: the nudge. The run remains unresponsive (no heartbeat).
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(outcomes, [RecoveryOutcome::Nudged { run_db_id: run.db_id }]);

    // Pass 2: sustained unresponsiveness regenerates.
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(120)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(outcomes.len(), 1);
    let outcome = outcomes.into_iter().next().unwrap();
    let RecoveryOutcome::Regenerated {
        run_db_id,
        new_run_db_id,
    } = outcome
    else {
        panic!("expected regeneration after the failed nudge");
    };
    assert_eq!(run_db_id, run.db_id);

    // The new run carries the ticket history: same ticket reference, fresh
    // session, Active.
    let all_runs = runs.for_ticket(&ticket.reference).await.unwrap();
    assert_eq!(all_runs.len(), 2);
    let new_run = all_runs
        .iter()
        .find(|candidate| candidate.db_id == new_run_db_id)
        .unwrap();
    assert_eq!(
        new_run.ticket_reference, ticket.reference,
        "the history is carried by the ticket pairing"
    );
    assert_eq!(new_run.status, RunStatus::Active);
    assert!(
        new_run.opencode_session_id.is_some(),
        "the regenerated run is immediately supervisable"
    );

    // A fresh session was created for it and prompted with the ticket history.
    assert!(driver.created.iter().any(|title| title.contains("(regenerated)")));
    let new_session = new_run.opencode_session_id.clone().unwrap();
    assert!(
        driver
            .prompted
            .iter()
            .any(|(session, prompt)| { session == &new_session && prompt.contains(ticket.reference.as_str()) }),
        "the regenerated session is prompted carrying the ticket history"
    );

    // The superseded run is Completed — the minute sweep won't recover it again.
    assert_eq!(
        runs.find(run.db_id).await.unwrap().unwrap().status,
        RunStatus::Completed
    );

    // NO duplicate artifacts or tickets (R7 idempotency).
    assert_eq!(Artifact::query().count().await.unwrap(), artifacts_before);
    assert_eq!(tickets.all().await.unwrap().len(), tickets_before);

    // Both attempts are logged.
    let attempts: Vec<_> = events
        .events_for(&ticket.reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.event_kind() == Some(EventKind::StallRecoveryAttempted))
        .collect();
    assert_eq!(attempts.len(), 2);
    assert!(attempts.iter().any(|event| event.detail.contains("nudge")));
    assert!(attempts.iter().any(|event| event.detail.contains("regenerate")));
}

/// add-session-recovery D5 — automatic-recovery parity: the regenerated run's
/// herdr tab restores in the TICKET's workspace, bound to its new session —
/// automatic recovery becomes as visible and recoverable as manual. The
/// stall events and the ledger stand unchanged (the test above still pins
/// them).
#[laravel::test]
async fn the_regenerated_run_carries_a_herdr_tab_in_the_tickets_workspace(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    let run = owning_run(runs, &ticket.reference, "ses_tabbed").await;
    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();

    // Pass 1 nudges, pass 2 regenerates (the established escalation).
    supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(120)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert!(
        matches!(
            outcomes.as_slice(),
            [RecoveryOutcome::Regenerated { new_run_db_id, .. }] if *new_run_db_id > 0
        ),
        "got {outcomes:?}"
    );

    // The ticket's workspace was ensured, and the new run's tab opened inside
    // it, bound to the NEW session under the run's session name (the label
    // reuse is intentional — D8).
    assert!(
        herdr.ensured.contains(&ticket.reference),
        "the regeneration ensures the ticket's workspace: {:?}",
        herdr.ensured
    );
    let new_run = runs
        .for_ticket(&ticket.reference)
        .await
        .unwrap()
        .into_iter()
        .find(|candidate| candidate.db_id != run.db_id)
        .expect("the regenerated run exists");
    assert_eq!(
        herdr.opened,
        [new_run.session_name.as_str()],
        "exactly one tab opens for the regeneration"
    );
    assert_eq!(
        herdr.opened_ids,
        [new_run.opencode_session_id.clone().unwrap()],
        "the tab binds the NEW session"
    );
    assert!(
        new_run.herdr_tab.is_some(),
        "the regenerated run carries the tab handle"
    );
}

/// add-session-recovery D5 fail-soft leg — a herdr failure NEVER fails the
/// regeneration: with the adapter's degraded (synthetic) workspace, the
/// regeneration stands and the run still attaches its tab.
#[laravel::test]
async fn a_tab_failure_never_fails_the_regeneration(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = DegradedWorkspaceHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    let run = owning_run(runs, &ticket.reference, "ses_degraded").await;
    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();

    supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(120)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert!(
        matches!(outcomes.as_slice(), [RecoveryOutcome::Regenerated { .. }]),
        "the degraded workspace never fails the regeneration: got {outcomes:?}"
    );

    let new_run = runs
        .for_ticket(&ticket.reference)
        .await
        .unwrap()
        .into_iter()
        .find(|candidate| candidate.db_id != run.db_id)
        .expect("the regenerated run exists");
    assert!(
        new_run.herdr_tab.is_some(),
        "the run still attaches its tab (the degradation rung)"
    );
    assert_eq!(herdr.opened.len(), 1, "the tab opened in the default workspace");
}

/// R7 — regeneration happens once per stalled run: after the superseded run
/// is Completed and the new run Active, further recovery passes are no-ops
/// (no runaway regeneration).
#[laravel::test]
async fn regeneration_happens_once_per_stalled_run(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    let run = owning_run(runs, &ticket.reference, "ses_once").await;
    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();
    supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(120)),
            Actor::Auto,
        )
        .await
        .unwrap();

    // A further pass is a no-op: nothing is stalled, nothing regenerates.
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(300)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert!(outcomes.is_empty(), "no runaway regeneration");
    assert_eq!(runs.for_ticket(&ticket.reference).await.unwrap().len(), 2);
    assert_eq!(
        runs.find(run.db_id).await.unwrap().unwrap().status,
        RunStatus::Completed,
        "the superseded run stays Completed"
    );
}

/// The `AlreadyRecovered` backstop: a run whose ledger already shows a
/// successful regeneration is left alone even if it is somehow Stalled again.
#[laravel::test]
async fn a_superseded_run_is_never_recovered_again(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (stall_timeout, _) = timeouts().await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    let run = owning_run(runs, &ticket.reference, "ses_superseded").await;
    runs.set_status(run.db_id, RunStatus::Stalled).await.unwrap();
    // A successful regeneration is already on the ledger for this run.
    events
        .record(
            &ticket.reference,
            EventKind::StallRecoveryAttempted,
            Actor::Auto,
            format!(
                "run #{}: regenerate — new run #999 carries the ticket history",
                run.db_id
            ),
        )
        .await
        .unwrap();

    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(outcomes, [RecoveryOutcome::AlreadyRecovered { run_db_id: run.db_id }]);
    assert!(driver.prompted.is_empty());
    assert!(driver.created.is_empty());
}

/// A stalled run referencing no ticket row is skipped fail-closed (tickets
/// are never hard-deleted, so this is a data inconsistency).
#[laravel::test]
async fn a_stalled_run_referencing_no_ticket_is_skipped_fail_closed(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let runs = AgentRunRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let run = owning_run(runs, "KB-GHOST", "ses_ghost").await;
    runs.set_status(run.db_id, RunStatus::Stalled).await.unwrap();

    let outcomes = supervisor
        .recover_stalled_runs(&mut driver, &mut herdr, future(Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();
    assert_eq!(outcomes, [RecoveryOutcome::TicketMissing { run_db_id: run.db_id }]);
    assert!(driver.prompted.is_empty());
}

/// R7 — failed attempts are logged and escalation still happens: a failed
/// nudge consumes the run's first step; the next pass escalates to
/// regeneration (which also fails here), and the run stays Stalled.
#[laravel::test]
async fn failed_nudge_and_regeneration_are_logged_and_escalate(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let tickets = TicketRepository;
    let (heartbeat_timeout, stall_timeout) = timeouts().await;
    let mut driver = FailingDriver;
    let mut herdr = RecordingHerdr::default();

    let ticket = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    tickets
        .set_status(&ticket.reference, app::domain::TicketStatus::InProgress)
        .await
        .unwrap();
    let run = owning_run(runs, &ticket.reference, "ses_fail").await;
    supervisor
        .sweep_stalls(future(heartbeat_timeout + Duration::from_secs(60)), Actor::Auto)
        .await
        .unwrap();

    // Pass 1: the nudge fails (OpenCode unreachable) — the attempt is logged.
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(60)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert!(
        matches!(outcomes.as_slice(), [RecoveryOutcome::NudgeFailed { run_db_id, .. }] if *run_db_id == run.db_id),
        "got {outcomes:?}"
    );

    // Pass 2: escalation to regeneration, which also fails — logged, and the
    // run stays Stalled (nothing superseded it).
    let outcomes = supervisor
        .recover_stalled_runs(
            &mut driver,
            &mut herdr,
            future(stall_timeout + Duration::from_secs(120)),
            Actor::Auto,
        )
        .await
        .unwrap();
    assert!(
        matches!(outcomes.as_slice(), [RecoveryOutcome::RegenerateFailed { run_db_id, .. }] if *run_db_id == run.db_id),
        "got {outcomes:?}"
    );
    assert_eq!(runs.find(run.db_id).await.unwrap().unwrap().status, RunStatus::Stalled);

    let attempts: Vec<_> = events
        .events_for(&ticket.reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.event_kind() == Some(EventKind::StallRecoveryAttempted))
        .collect();
    assert_eq!(attempts.len(), 2, "every attempt is logged");
    assert!(attempts[0].detail.contains("nudge") && attempts[0].detail.contains("failed"));
    assert!(attempts[1].detail.contains("regenerate") && attempts[1].detail.contains("failed"));
}

/// R8 — pause/resume: Paused and Resumed events with the caller's actor;
/// resume re-stamps liveness so the run gets a fresh silence window (a stale
/// pre-pause heartbeat does not instantly re-stall it). Only an Active run
/// pauses; only a Paused run resumes.
#[laravel::test]
async fn pause_and_resume_log_events_and_refresh_the_liveness_window(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let (heartbeat_timeout, _) = timeouts().await;
    let run = owning_run(runs, "KB-9", "ses_pr").await;

    let paused = supervisor.pause_run(run.db_id, Actor::HumanUi).await.unwrap();
    assert_eq!(paused.status, RunStatus::Paused);

    let resumed = supervisor.resume_run(run.db_id, Actor::HumanUi).await.unwrap();
    assert_eq!(resumed.status, RunStatus::Active);
    assert!(
        resumed.last_heartbeat_at.is_some(),
        "resume opens a fresh liveness window"
    );

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::Paused));
    assert_eq!(recorded[0].actor_channel(), Some(Actor::HumanUi));
    assert_eq!(recorded[1].event_kind(), Some(EventKind::Resumed));
    assert_eq!(recorded[1].actor_channel(), Some(Actor::HumanUi));

    // The resumed run survives a sweep inside its fresh window.
    assert!(
        supervisor
            .sweep_stalls(future(heartbeat_timeout - Duration::from_secs(60)), Actor::Auto)
            .await
            .unwrap()
            .is_empty()
    );

    // Guards: only an ACTIVE run pauses; only a PAUSED run resumes.
    supervisor.pause_run(run.db_id, Actor::Auto).await.unwrap();
    assert_eq!(
        supervisor
            .pause_run(run.db_id, Actor::Auto)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422,
        "a paused run is already paused"
    );
    supervisor.resume_run(run.db_id, Actor::Auto).await.unwrap();
    assert_eq!(
        supervisor
            .resume_run(run.db_id, Actor::Auto)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422,
        "an active run is not paused"
    );
}

/// R8 — message injection: the typed message is delivered to the run's
/// OpenCode session (targeted by the persisted session id) and logged as
/// MessageInjected with the caller's actor. Runs without a session id, and
/// runs that are not executing, are refused.
#[laravel::test]
async fn message_injection_targets_the_runs_session_and_logs(_app: Application) {
    let supervisor = AgentSupervisorService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let mut driver = RecordingDriver::default();
    let run = owning_run(runs, "KB-9", "ses_inject").await;

    let injected = supervisor
        .inject_message(
            &mut driver,
            run.db_id,
            "please prioritize the auth tests",
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(injected.db_id, run.db_id);
    assert_eq!(
        driver.prompted,
        [("ses_inject".to_string(), "please prioritize the auth tests".to_string())],
        "the message targets the run's OpenCode session"
    );

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::MessageInjected));
    assert_eq!(recorded[0].actor_channel(), Some(Actor::OverseerAgent));
    assert!(recorded[0].detail.contains("please prioritize the auth tests"));

    // A run without a session id cannot be injected into.
    let orphan = runs
        .create(NewAgentRun {
            ticket_reference: "KB-9".to_string(),
            role: None,
            session_name: owning_session_name("KB-9"),
            opencode_session_id: None,
        })
        .await
        .unwrap();
    assert_eq!(
        supervisor
            .inject_message(&mut driver, orphan.db_id, "hello", Actor::Auto)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422
    );

    // A paused run's agent is not executing — no injection.
    let paused = owning_run(runs, "KB-10", "ses_paused_inject").await;
    runs.set_status(paused.db_id, RunStatus::Paused).await.unwrap();
    assert_eq!(
        supervisor
            .inject_message(&mut driver, paused.db_id, "hello", Actor::Auto)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422
    );
    assert_eq!(driver.prompted.len(), 1, "refused injections never reach the session");
}

/// Session-id persistence (the pre-approved D-part-3b extension): acceptance
/// stores the owning session's id; roster spawn stores each sub-agent's id;
/// both round-trip through the repository.
#[laravel::test]
async fn acceptance_and_roster_spawn_persist_the_opencode_session_ids(_app: Application) {
    let service = AgentIntegrationService::new();
    let runs = AgentRunRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let owner_session = SessionId::new("ses_owner_3b");

    let owner = service
        .accept_ticket(
            &mut driver,
            &mut herdr,
            owner_session.clone(),
            "KB-9",
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(
        owner.opencode_session_id.as_deref(),
        Some("ses_owner_3b"),
        "acceptance stores the owning session id"
    );
    assert_eq!(
        runs.find(owner.db_id)
            .await
            .unwrap()
            .unwrap()
            .opencode_session_id
            .as_deref(),
        Some("ses_owner_3b"),
        "the session id round-trips through the repository"
    );

    let roster = service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                stage: Stage::Spec,
                owning_session: &owner_session,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();
    for run in &roster {
        assert!(
            run.opencode_session_id.is_some(),
            "every roster run carries its sub-session id"
        );
    }
    assert_ne!(
        roster[0].opencode_session_id, roster[1].opencode_session_id,
        "each sub-agent gets its own session"
    );
}
