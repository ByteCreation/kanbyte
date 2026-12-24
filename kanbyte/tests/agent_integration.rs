//! Phase D gate — D-part-3a agent integration (task 4.5) tests for R1–R4.
//!
//! The service composes the Phase C repositories and drives OpenCode sessions
//! through the domain [`SessionDriver`] port; these tests pass FAKE adapters
//! (the B8 swap pattern, generic instead of `dyn` because the port is async)
//! and a recording herdr, on the isolated test database. R6–R8 (D-part-3b) are
//! deliberately absent.

use laravel::Application;

use app::application::agent_integration::{AgentIntegrationService, RosterSpawn};
use app::application::event_log::EventLogService;
use app::domain::{
    Actor, EventKind, Herdr, HerdrTabId, HerdrWorkspaceId, RosterKey, SessionDriver, SessionDriverError, SessionId,
    Stage, SubAgentRole, ThinkingFallback, ThinkingLevel,
};
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::sub_agents::{NewSubAgent, SubAgentRepository};

/// Recording [`SessionDriver`] fake: stands in for the real reqwest adapter
/// and proves what the service drove (the B8 pattern).
#[derive(Default)]
struct RecordingDriver {
    renamed: Vec<(String, String)>,
    prompted: Vec<(String, String)>,
    archived: Vec<String>,
    spawned: Vec<(String, String, ThinkingLevel)>,
    next_id: u32,
}

impl SessionDriver for RecordingDriver {
    async fn create_session(&mut self, _title: &str) -> Result<SessionId, SessionDriverError> {
        Ok(self.next_id())
    }

    async fn rename_session(&mut self, session: &SessionId, title: &str) -> Result<(), SessionDriverError> {
        self.renamed.push((session.as_str().to_string(), title.to_string()));
        Ok(())
    }

    async fn send_prompt(&mut self, session: &SessionId, prompt: &str) -> Result<(), SessionDriverError> {
        self.prompted.push((session.as_str().to_string(), prompt.to_string()));
        Ok(())
    }

    async fn archive_session(&mut self, session: &SessionId) -> Result<(), SessionDriverError> {
        self.archived.push(session.as_str().to_string());
        Ok(())
    }

    async fn session_available(&mut self, _session: &SessionId) -> bool {
        true
    }

    async fn spawn_sub_agent(
        &mut self,
        parent: &SessionId,
        title: &str,
        thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        self.spawned
            .push((parent.as_str().to_string(), title.to_string(), thinking));
        Ok(self.next_id())
    }
}

impl RecordingDriver {
    fn next_id(&mut self) -> SessionId {
        self.next_id += 1;
        SessionId::new(format!("ses_{}", self.next_id))
    }
}

/// Minimal second adapter: same port, no recording — proves the service code
/// is substitutable across adapters, not tied to one fake.
#[derive(Default)]
struct MinimalDriver;

impl SessionDriver for MinimalDriver {
    async fn create_session(&mut self, _title: &str) -> Result<SessionId, SessionDriverError> {
        Ok(SessionId::new("ses_min"))
    }

    async fn rename_session(&mut self, _session: &SessionId, _title: &str) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn send_prompt(&mut self, _session: &SessionId, _prompt: &str) -> Result<(), SessionDriverError> {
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
        _title: &str,
        _thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        Ok(SessionId::new("ses_min_sub"))
    }
}

/// Session driver whose archive ALWAYS fails (the fail-soft test double,
/// add-agent-lifecycle-archive D4): records every attempt; every other
/// method succeeds.
#[derive(Default)]
struct FailingArchiveDriver {
    attempts: Vec<String>,
}

impl SessionDriver for FailingArchiveDriver {
    async fn create_session(&mut self, _title: &str) -> Result<SessionId, SessionDriverError> {
        Ok(SessionId::new("ses_fail"))
    }

    async fn rename_session(&mut self, _session: &SessionId, _title: &str) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn send_prompt(&mut self, _session: &SessionId, _prompt: &str) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn archive_session(&mut self, session: &SessionId) -> Result<(), SessionDriverError> {
        self.attempts.push(session.as_str().to_string());
        Err(SessionDriverError::Unreachable("test double: server down".to_string()))
    }

    async fn session_available(&mut self, _session: &SessionId) -> bool {
        true
    }

    async fn spawn_sub_agent(
        &mut self,
        _parent: &SessionId,
        _title: &str,
        _thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        Ok(SessionId::new("ses_fail_sub"))
    }
}

/// Recording [`Herdr`] fake (mirrors tests/herdr_adapter_swap.rs).
#[derive(Default)]
struct RecordingHerdr {
    opened: Vec<String>,
    opened_ids: Vec<String>,
    opened_in: Vec<HerdrWorkspaceId>,
    ensured: Vec<String>,
    workspaces: Vec<(String, HerdrWorkspaceId)>,
    closed: Vec<HerdrTabId>,
    closed_workspaces: Vec<String>,
    archived: Vec<String>,
    next_tab_id: u64,
    next_workspace_id: u64,
}

impl Herdr for RecordingHerdr {
    fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId {
        self.ensured.push(ticket_ref.to_string());
        // One workspace per reference: a repeat ensure reuses the handle
        // (idempotency, add-herdr-ticket-workspaces D1).
        if let Some((_, workspace)) = self.workspaces.iter().find(|(seen, _)| seen == ticket_ref) {
            return *workspace;
        }
        let workspace = HerdrWorkspaceId::new(self.next_workspace_id);
        self.next_workspace_id += 1;
        self.workspaces.push((ticket_ref.to_string(), workspace));
        workspace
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

/// R1 — acceptance: the owning agent's session is renamed to
/// `{REF} KANBYTE` (add-session-naming), the owning run (role `None`) is
/// minted as the
/// pairing record, the herdr tab opens and attaches, and the rename is logged
/// as a `SubAgentRenamed` event with the caller's actor.
#[laravel::test]
async fn acceptance_renames_the_owning_session_and_mints_the_pairing_run(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let runs = AgentRunRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    let run = service
        .accept_ticket(&mut driver, &mut herdr, session.clone(), "KB-9", Actor::OverseerAgent)
        .await
        .unwrap();

    assert_eq!(driver.renamed, [("ses_owner".to_string(), "KB-9 KANBYTE".to_string())]);
    assert_eq!(run.role, None, "the owning run is the pairing record");
    assert_eq!(run.session_name, "KB-9 KANBYTE");
    assert_eq!(herdr.opened, ["KB-9 KANBYTE"], "roster tabs follow the owner's");
    assert_eq!(
        herdr.opened_ids,
        ["ses_owner"],
        "the owning tab binds the owning session"
    );
    assert!(run.herdr_tab.is_some(), "the owner's tab attaches to the run");

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::SubAgentRenamed));
    assert_eq!(recorded[0].actor_channel(), Some(Actor::OverseerAgent));
    assert!(recorded[0].detail.contains("KB-9 KANBYTE"));

    // The run is discoverable as the ticket's owning run.
    let ticket_runs = runs.for_ticket("KB-9").await.unwrap();
    assert_eq!(ticket_runs.len(), 1);
    assert_eq!(ticket_runs[0].role, None);
}

/// R1 — acceptance is idempotent: a retried acceptance never duplicates the
/// run, the rename, or the event.
#[laravel::test]
async fn acceptance_is_idempotent(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    let first = service
        .accept_ticket(&mut driver, &mut herdr, session.clone(), "KB-9", Actor::Auto)
        .await
        .unwrap();
    let second = service
        .accept_ticket(&mut driver, &mut herdr, session, "KB-9", Actor::Auto)
        .await
        .unwrap();

    assert_eq!(first.db_id, second.db_id);
    assert_eq!(driver.renamed.len(), 1, "a retry must not rename again");
    assert_eq!(herdr.opened.len(), 1, "a retry must not reopen the tab");
    assert_eq!(events.events_for("KB-9").await.unwrap().len(), 1);
}

/// R2/R3 — roster spawn: one sub-agent per roster role, named `{ref} {ticket
/// type} {role display name}` (add-session-naming), each on
/// its own herdr tab in roster order just after the owner's; every spawn logs
/// a `SubAgentSpawned` event and persists run + sub-agent rows.
#[laravel::test]
async fn roster_spawn_names_each_role_on_its_own_tab(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let sub_agents = SubAgentRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    let runs = service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &session,
                stage: Stage::Spec,
                high_available: true,
            },
            Actor::OverseerAgent,
        )
        .await
        .unwrap();

    assert_eq!(
        driver.spawned,
        [
            (
                "ses_owner".to_string(),
                "KB-9 Spec SPEC-WRITER".to_string(),
                ThinkingLevel::Default
            ),
            (
                "ses_owner".to_string(),
                "KB-9 Spec SPEC-REVIEWER".to_string(),
                ThinkingLevel::High
            ),
        ],
        "roster order drives the spawn — one tab per role"
    );
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].role, Some(SubAgentRole::SpecWriter));
    assert_eq!(runs[1].role, Some(SubAgentRole::SpecReviewer));
    assert_eq!(
        herdr.opened,
        ["KB-9 Spec SPEC-WRITER", "KB-9 Spec SPEC-REVIEWER"],
        "tabs open in roster order"
    );
    assert_eq!(
        herdr.opened_ids,
        ["ses_1", "ses_2"],
        "each roster tab binds its OWN sub-agent session, not the owning one"
    );
    assert!(runs.iter().all(|run| run.herdr_tab.is_some()));

    let stored = sub_agents.for_ticket("KB-9").await.unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].name, "SPEC-WRITER");
    assert_eq!(stored[1].session_name, "KB-9 Spec SPEC-REVIEWER");
    assert!(stored.iter().all(|sub| sub.archived_at.is_none()));

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(
        recorded
            .iter()
            .filter(|e| e.event_kind() == Some(EventKind::SubAgentSpawned))
            .count(),
        2
    );
    assert!(
        !recorded
            .iter()
            .any(|e| e.event_kind() == Some(EventKind::ThinkingFallbackRecorded)),
        "high thinking available means no fallback"
    );
}

/// R2 — the thinking policy: with high thinking unavailable the reviewer falls
/// back to default, the fallback is recorded on the run AND logged as a
/// `ThinkingFallbackRecorded` event; builders never fall back.
#[laravel::test]
async fn reviewer_falls_back_when_high_thinking_is_unavailable(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    let runs = service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &session,
                stage: Stage::Spec,
                high_available: false,
            },
            Actor::Auto,
        )
        .await
        .unwrap();

    assert_eq!(runs[0].thinking, ThinkingLevel::Default, "builders run on default");
    assert_eq!(runs[1].thinking, ThinkingLevel::Default, "the reviewer falls back");
    assert_eq!(
        runs[1].fallback,
        Some(ThinkingFallback {
            requested: ThinkingLevel::High,
            actual: ThinkingLevel::Default,
        }),
        "the fallback is recorded on the reviewer run"
    );
    assert_eq!(runs[0].fallback, None, "builders do not fall back");

    let recorded = events.events_for("KB-9").await.unwrap();
    let fallbacks: Vec<_> = recorded
        .iter()
        .filter(|e| e.event_kind() == Some(EventKind::ThinkingFallbackRecorded))
        .collect();
    assert_eq!(fallbacks.len(), 1, "exactly one fallback is logged");
    assert!(fallbacks[0].detail.contains("SPEC-REVIEWER"));
}

/// R3 — the roster key distinguishes the Tasks ticket's two roster contexts:
/// building the task list vs executing it.
#[laravel::test]
async fn roster_key_distinguishes_building_from_executing_tasks(_app: Application) {
    let service = AgentIntegrationService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-10",
                roster_key: RosterKey::Tasks,
                stage: Stage::Tasks,
                owning_session: &session,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();
    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-11",
                roster_key: RosterKey::ExecuteTasks,
                stage: Stage::Tasks,
                owning_session: &session,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();

    let spawned_titles: Vec<&str> = driver.spawned.iter().map(|(_, title, _)| title.as_str()).collect();
    assert_eq!(
        spawned_titles,
        [
            "KB-10 Tasks TASK-BUILDER",
            "KB-10 Tasks TASK-REVIEWER",
            "KB-11 Tasks TASK-EXECUTOR",
            "KB-11 Tasks TASK-EXECUTOR-REVIEWER",
        ]
    );
}

/// A degraded-workspace fake (the add-herdr-ticket-workspaces fail-soft
/// double): `ensure_workspace` always answers the adapter's synthetic
/// (unregistered) handle — the create-failure rung — while tabs still open.
/// The wiring must treat workspace acquisition as degradable: the spawn
/// stands, the tabs open in the default workspace.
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

/// add-herdr-ticket-workspaces — the ticket's workspace is ensured BEFORE
/// the owning tab opens, and the owning + roster tabs all carry the ticket's
/// workspace handle: one workspace per reference, no second workspace.
#[laravel::test]
async fn owning_and_roster_tabs_land_inside_the_tickets_workspace(_app: Application) {
    let service = AgentIntegrationService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    service
        .accept_ticket(&mut driver, &mut herdr, session.clone(), "KB-9", Actor::OverseerAgent)
        .await
        .unwrap();
    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &session,
                stage: Stage::Spec,
                high_available: true,
            },
            Actor::OverseerAgent,
        )
        .await
        .unwrap();

    assert_eq!(
        herdr.ensured,
        ["KB-9", "KB-9", "KB-9"],
        "acceptance ensures the workspace, each roster tab's ensure is idempotent"
    );
    assert_eq!(
        herdr.workspaces.len(),
        1,
        "ONE workspace for the reference — never a second"
    );
    assert!(
        herdr.opened_in.iter().all(|workspace| *workspace == herdr.opened_in[0]),
        "the owning + both roster tabs carry the ticket's workspace handle: {:?}",
        herdr.opened_in
    );
    assert_eq!(
        herdr.opened,
        ["KB-9 KANBYTE", "KB-9 Spec SPEC-WRITER", "KB-9 Spec SPEC-REVIEWER"]
    );
}

/// add-herdr-ticket-workspaces — a LATER tab-opening spawn of the same
/// ticket (a second roster spawn) reuses the same workspace: the idempotent
/// ensure resolves by the ticket reference, so no second workspace exists.
#[laravel::test]
async fn a_second_roster_spawn_reuses_the_tickets_workspace(_app: Application) {
    let service = AgentIntegrationService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &session,
                stage: Stage::Spec,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();
    // A later tab-opening path for the SAME reference (the re-Go / retry
    // shape): the ensure re-resolves — the fake's one-workspace-per-reference
    // rule is the trait's idempotency contract.
    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                stage: Stage::Spec,
                owning_session: &session,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();

    assert_eq!(herdr.workspaces.len(), 1, "no second workspace for the reference");
    assert!(
        herdr.opened_in.iter().all(|workspace| *workspace == herdr.opened_in[0]),
        "all four tabs — both rosters — sit in the SAME workspace: {:?}",
        herdr.opened_in
    );
    assert_eq!(herdr.opened.len(), 4);
}

/// add-herdr-ticket-workspaces fail-soft leg — a workspace failure NEVER
/// fails the spawn: with the adapter's degraded (synthetic) workspace,
/// acceptance and roster spawn both stand and the tabs still open.
#[laravel::test]
async fn a_workspace_failure_never_fails_the_spawn(_app: Application) {
    let service = AgentIntegrationService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = DegradedWorkspaceHerdr::default();
    let session = SessionId::new("ses_owner");

    let run = service
        .accept_ticket(&mut driver, &mut herdr, session.clone(), "KB-9", Actor::OverseerAgent)
        .await
        .unwrap();
    assert!(run.herdr_tab.is_some(), "the owning run still attaches its tab");

    let runs = service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &session,
                stage: Stage::Spec,
                high_available: true,
            },
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(runs.len(), 2, "the roster spawns stand despite the degraded workspace");
    assert_eq!(
        herdr.opened,
        ["KB-9 KANBYTE", "KB-9 Spec SPEC-WRITER", "KB-9 Spec SPEC-REVIEWER"],
        "the tabs open in the default workspace (the degradation rung)"
    );
}

/// R2 — every reviewer sign-off iteration is logged; the act belongs to the
/// reviewer, so a non-reviewer run is refused.
#[laravel::test]
async fn signoff_iterations_log_on_the_reviewer_only(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let session = SessionId::new("ses_owner");

    let runs = service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &session,
                stage: Stage::Spec,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();
    let (builder, reviewer) = (runs[0].db_id, runs[1].db_id);

    let run = service
        .record_signoff_iteration(reviewer, Actor::OverseerAgent)
        .await
        .unwrap();
    assert_eq!(run.signoff_iterations, 1);
    let run = service
        .record_signoff_iteration(reviewer, Actor::OverseerAgent)
        .await
        .unwrap();
    assert_eq!(run.signoff_iterations, 2, "stages iterate until sign-off");

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(
        recorded
            .iter()
            .filter(|e| e.event_kind() == Some(EventKind::ReviewerSignoffIteration))
            .count(),
        2
    );

    let error = service
        .record_signoff_iteration(builder, Actor::Auto)
        .await
        .unwrap_err();
    assert_eq!(error.status().as_u16(), 422, "sign-off is the reviewer's act");
}

/// R4 — a stage trigger archives the OUTGOING roster: every live sub-agent
/// whose role is not the incoming roster's — herdr session archived + tab
/// closed, run tab cleared, `archived_at` stamped, the sub-agent's OpenCode
/// session soft-archived through the driver (add-agent-lifecycle-archive), one
/// `SubAgentArchived` event per sub-agent on the ticket's history. The owning
/// agent's tab and runs survive; a ticket with nothing live is a no-op;
/// retries never duplicate archival or driver calls.
#[laravel::test]
async fn stage_advance_archives_the_outgoing_rosters_sub_agents(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let sub_agents = SubAgentRepository;
    let runs = AgentRunRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let owner_session = SessionId::new("ses_owner9");

    // KB-9 carries the Spec roster (what the ticket's Spec stage spawned).
    let owner_run = service
        .accept_ticket(&mut driver, &mut herdr, owner_session.clone(), "KB-9", Actor::Auto)
        .await
        .unwrap();
    let owner_tab = owner_run.herdr_tab.unwrap();
    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-9",
                roster_key: RosterKey::Spec,
                owning_session: &owner_session,
                stage: Stage::Spec,
                high_available: true,
            },
            Actor::Auto,
        )
        .await
        .unwrap();

    // The ticket advances (the create-tasks trigger): the incoming Tasks
    // roster's roles differ from the Spec pair's — the outgoing pair archives
    // BEFORE the incoming roster lands.
    let archived = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-9",
            RosterKey::Tasks,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(archived, 2, "both KB-9 Spec sub-agents archive");

    assert_eq!(
        herdr.archived,
        ["KB-9 Spec SPEC-WRITER", "KB-9 Spec SPEC-REVIEWER"],
        "only sub-agent sessions archive"
    );
    assert_eq!(
        driver.archived,
        ["ses_1".to_string(), "ses_2".to_string()],
        "each sub-agent's OpenCode session soft-archives with its herdr close (the roster's spawn ids)"
    );
    assert_eq!(herdr.closed.len(), 2, "each sub-agent's herdr tab closes with it");
    assert!(
        !herdr.closed.contains(&owner_tab),
        "the owning agent's tab survives stage advance"
    );

    let stored = sub_agents.for_ticket("KB-9").await.unwrap();
    assert!(
        stored.iter().all(|sub| sub.archived_at.is_some()),
        "archival is stamped"
    );
    assert_eq!(sub_agents.live_for_ticket("KB-9").await.unwrap().len(), 0);

    let kb9_runs = runs.for_ticket("KB-9").await.unwrap();
    let owner_run = kb9_runs.iter().find(|run| run.role.is_none()).unwrap();
    assert_eq!(owner_run.herdr_tab, Some(owner_tab), "the owning run keeps its tab");
    for run in kb9_runs.iter().filter(|run| run.role.is_some()) {
        assert_eq!(run.herdr_tab, None, "sub-agent runs lose their tab");
    }

    let recorded = events.events_for("KB-9").await.unwrap();
    assert_eq!(
        recorded
            .iter()
            .filter(|e| e.event_kind() == Some(EventKind::SubAgentArchived))
            .count(),
        2,
        "one archival event per sub-agent, on the ticket's own history"
    );

    // Idempotent: a retried stage start archives nothing new — neither
    // KanByte-side nor on the OpenCode server.
    let again = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-9",
            RosterKey::Tasks,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(again, 0);
    assert_eq!(
        driver.archived.len(),
        2,
        "the retried start re-archives no OpenCode session"
    );
    assert_eq!(
        events
            .events_for("KB-9")
            .await
            .unwrap()
            .iter()
            .filter(|e| e.event_kind() == Some(EventKind::SubAgentArchived))
            .count(),
        2
    );

    // A ticket with no live sub-agents: the call is a no-op.
    let fresh = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-10",
            RosterKey::Tasks,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(fresh, 0);
}

/// Single-ticket-lifecycle regression — a rework RESPAWN reuses the roster's
/// session name on the SAME reference (the liveness-aware guard respawns a
/// stepped-back stage's roster instead of no-oping). The archival's run
/// pairing must resolve to the LIVE sub-agent's OWN run — the LAST run
/// carrying the session name — not the first (an already-archived
/// predecessor's). Otherwise the respawn's OpenCode session never soft-
/// archives and its herdr tab handle never clears, so the stage-advance /
/// Done-close archival silently misses it (the chain model never hit this —
/// its rework minted a NEW ticket, so names never collided on one reference).
#[laravel::test]
async fn a_respawned_rosters_archival_targets_the_respawns_own_run(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let sub_agents = SubAgentRepository;
    let runs = AgentRunRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    let owner_session = SessionId::new("ses_owner_respawn");

    service
        .accept_ticket(&mut driver, &mut herdr, owner_session.clone(), "KB-77", Actor::Auto)
        .await
        .unwrap();

    // The ExecuteTasks roster spawns (the first execute pair): TASK-EXECUTOR
    // and TASK-EXECUTOR-REVIEWER — driver ids ses_1 / ses_2.
    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-77",
                roster_key: RosterKey::ExecuteTasks,
                owning_session: &owner_session,
                stage: Stage::Tasks,
                high_available: false,
            },
            Actor::Auto,
        )
        .await
        .unwrap();

    // The stage advance archives the execute pair — its OpenCode sessions
    // ses_1 / ses_2 soft-archive.
    let first = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-77",
            RosterKey::ExecuteReview,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(first, 2);
    assert_eq!(driver.archived, ["ses_1".to_string(), "ses_2".to_string()]);

    // The rework RESPAWN: the SAME ExecuteTasks roster spawns again on the
    // SAME reference — the session names are reused; the driver ids are now
    // ses_3 / ses_4.
    service
        .spawn_roster(
            &mut driver,
            &mut herdr,
            RosterSpawn {
                ticket_reference: "KB-77",
                roster_key: RosterKey::ExecuteTasks,
                owning_session: &owner_session,
                stage: Stage::Tasks,
                high_available: false,
            },
            Actor::Auto,
        )
        .await
        .unwrap();

    // The respawn pair archives: the pairing must hit the RESPAWN's runs
    // (ses_3 / ses_4), NOT the already-archived predecessor's (ses_1 / ses_2)
    // — the bug this test pins.
    let second = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-77",
            RosterKey::ExecuteReview,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(second, 2);
    assert_eq!(
        driver.archived,
        [
            "ses_1".to_string(),
            "ses_2".to_string(),
            "ses_3".to_string(),
            "ses_4".to_string()
        ],
        "each roster instance's OWN OpenCode session archives exactly once — the respawn (ses_3/ses_4), never the predecessor's (ses_1/ses_2) again"
    );

    // Every roster run on the ticket lost its herdr tab with its sub-agent
    // (the respawn's included — the predecessor's cleared too).
    let kb77_runs = runs.for_ticket("KB-77").await.unwrap();
    let roster_runs: Vec<_> = kb77_runs.iter().filter(|run| run.role.is_some()).collect();
    assert_eq!(roster_runs.len(), 4, "two roster instances × two roles");
    assert!(
        roster_runs.iter().all(|run| run.herdr_tab.is_none()),
        "every roster run's tab cleared with its sub-agent"
    );

    // Four SubAgentArchived events — one per sub-agent instance; nothing live.
    let recorded = events.events_for("KB-77").await.unwrap();
    assert_eq!(
        recorded
            .iter()
            .filter(|e| e.event_kind() == Some(EventKind::SubAgentArchived))
            .count(),
        4
    );
    assert_eq!(sub_agents.live_for_ticket("KB-77").await.unwrap().len(), 0);
}

/// add-agent-lifecycle-archive task 2 — fail-soft (D4): an OpenCode archive
/// failure NEVER fails the stage start. The driver IS called, the failure is
/// swallowed (warned), and the KanByte-side archival stands in full: herdr
/// close, `archived_at` stamp, and the `SubAgentArchived` events.
#[laravel::test]
async fn an_opencode_archive_failure_never_fails_the_stage_start(_app: Application) {
    let service = AgentIntegrationService::new();
    let events = EventLogService::new();
    let sub_agents = SubAgentRepository;
    let mut driver = FailingArchiveDriver::default();
    let mut herdr = RecordingHerdr::default();

    // The roster-spawn shape: a sub-agent run carrying its session id.
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: "KB-9".to_string(),
            role: Some(SubAgentRole::SpecWriter),
            session_name: "KB-9 Spec SPEC-WRITER".to_string(),
            opencode_session_id: Some("ses_9a".to_string()),
        })
        .await
        .unwrap();
    sub_agents
        .create(NewSubAgent {
            ticket_reference: "KB-9".to_string(),
            role: SubAgentRole::SpecWriter,
            name: "ada".to_string(),
            session_name: "KB-9 Spec SPEC-WRITER".to_string(),
        })
        .await
        .unwrap();

    // The ticket advances: the SpecWriter is not the incoming Tasks roster's —
    // it archives, and the driver failure never fails the stage start.
    let archived = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-9",
            RosterKey::Tasks,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(archived, 1, "the stage start stands despite the driver failure");
    assert_eq!(driver.attempts, ["ses_9a".to_string()], "the driver WAS called");
    assert_eq!(herdr.archived, ["KB-9 Spec SPEC-WRITER"], "the herdr side stands");
    assert!(
        sub_agents.live_for_ticket("KB-9").await.unwrap().is_empty(),
        "the archival is stamped"
    );
    assert_eq!(
        events
            .events_for("KB-9")
            .await
            .unwrap()
            .iter()
            .filter(|e| e.event_kind() == Some(EventKind::SubAgentArchived))
            .count(),
        1,
        "the event audit stands"
    );
}

/// A pre-D-part-3b sub-agent run carries no session id: the herdr side
/// archives as before, and the OpenCode side is never touched (nothing to
/// archive — no speculative call).
#[laravel::test]
async fn sub_agents_without_a_session_never_touch_the_driver(_app: Application) {
    let service = AgentIntegrationService::new();
    let sub_agents = SubAgentRepository;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: "KB-9".to_string(),
            role: Some(SubAgentRole::SpecReviewer),
            session_name: "KB-9 Spec SPEC-REVIEWER".to_string(),
            opencode_session_id: None,
        })
        .await
        .unwrap();
    sub_agents
        .create(NewSubAgent {
            ticket_reference: "KB-9".to_string(),
            role: SubAgentRole::SpecReviewer,
            name: "bo".to_string(),
            session_name: "KB-9 Spec SPEC-REVIEWER".to_string(),
        })
        .await
        .unwrap();

    let archived = service
        .archive_outgoing_roster(
            &mut driver,
            &mut herdr,
            "KB-9",
            RosterKey::Tasks,
            "archived on stage advance",
            Actor::Auto,
        )
        .await
        .unwrap();
    assert_eq!(archived, 1, "the KanByte-side archival completes");
    assert!(driver.archived.is_empty(), "no session id — no driver call");
    assert_eq!(herdr.archived, ["KB-9 Spec SPEC-REVIEWER"]);
}

/// B8 swap pattern at the service level: the same generic service code drives
/// two different session adapters with identical roster outcomes.
#[laravel::test]
async fn the_service_drives_any_session_driver_adapter(_app: Application) {
    let service = AgentIntegrationService::new();

    async fn spawn_spec_roster<D: SessionDriver>(service: AgentIntegrationService, driver: &mut D) -> Vec<String> {
        let mut herdr = RecordingHerdr::default();
        let session = SessionId::new("ses_owner");
        service
            .spawn_roster(
                driver,
                &mut herdr,
                RosterSpawn {
                    ticket_reference: "KB-9",
                    roster_key: RosterKey::Spec,
                    owning_session: &session,
                    stage: Stage::Spec,
                    high_available: true,
                },
                Actor::Auto,
            )
            .await
            .unwrap()
            .into_iter()
            .map(|run| run.session_name)
            .collect()
    }

    let mut recording = RecordingDriver::default();
    let mut minimal = MinimalDriver;

    let via_recording = spawn_spec_roster(service, &mut recording).await;
    let via_minimal = spawn_spec_roster(service, &mut minimal).await;

    assert_eq!(
        via_recording,
        [
            "KB-9 Spec SPEC-WRITER".to_string(),
            "KB-9 Spec SPEC-REVIEWER".to_string()
        ]
    );
    assert_eq!(via_minimal, via_recording, "roster outcomes are adapter-independent");
}
