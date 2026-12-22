//! add-live-agent-spawn gate tests: the L2 spawn sequence (generic core with
//! fake adapters), the `KANBYTE_LIVE_SPAWN` flag gate (L5), the no-existing-
//! runs guard (L4), the fail-soft audit contract (L7), and the Go handler's
//! wiring (the request never fails on a spawn failure).
//!
//! The fail-soft tests point `OPENCODE_API_URL` at a dead port: the real
//! reqwest adapter fails fast on connection refused, so the tests stay
//! hermetic without a live OpenCode server (and never reach one).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::live_spawn::LiveSpawnService;
use app::application::settings::SettingsService;
use app::application::stage_prompts::StagePromptStore;
use app::domain::{
    Actor, AgentRegistryEntry, AgentRepository, EdgeKind, Herdr, HerdrTabId, HerdrWorkspaceId, RunStatus,
    SessionDriver, SessionDriverError, SessionId, SettingKey, Stage, ThinkingLevel,
};
use app::infra::sqlite::agent_registry::SqliteAgentRepository;
use app::infra::sqlite::chain::ChainRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

/// Recording [`SessionDriver`] fake (mirrors tests/agent_integration.rs).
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

/// Driver that rejects archiving the listed sessions and succeeds on the rest
/// (the per-session fail-soft double, add-agent-lifecycle-archive D4); records
/// every attempt.
#[derive(Default)]
struct SelectiveFailDriver {
    fail_on: Vec<String>,
    attempts: Vec<String>,
    archived: Vec<String>,
}

impl SessionDriver for SelectiveFailDriver {
    async fn create_session(&mut self, _title: &str) -> Result<SessionId, SessionDriverError> {
        Ok(SessionId::new("ses_sel"))
    }

    async fn rename_session(&mut self, _session: &SessionId, _title: &str) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn send_prompt(&mut self, _session: &SessionId, _prompt: &str) -> Result<(), SessionDriverError> {
        Ok(())
    }

    async fn archive_session(&mut self, session: &SessionId) -> Result<(), SessionDriverError> {
        let id = session.as_str().to_string();
        self.attempts.push(id.clone());
        if self.fail_on.contains(&id) {
            Err(SessionDriverError::Unreachable("test double: server down".to_string()))
        } else {
            self.archived.push(id);
            Ok(())
        }
    }

    async fn spawn_sub_agent(
        &mut self,
        _parent: &SessionId,
        _title: &str,
        _thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        Ok(SessionId::new("ses_sel_sub"))
    }
}

/// A linear chain over `stages` (references are deterministic: KB-1 first),
/// with the chain edges the traversal needs (Generated + ClosedBy + Origin).
async fn chain_of(stages: Vec<Stage>) -> Vec<String> {
    let mut references = Vec::new();
    for stage in stages {
        let ticket = TicketRepository
            .create(NewTicket {
                title: format!("{stage:?} ticket"),
                description: "the chain-close test's ticket".to_string(),
                stage,
                tags: vec![],
            })
            .await
            .unwrap();
        references.push(ticket.reference);
    }
    for window in references.windows(2) {
        let (predecessor, successor) = (&window[0], &window[1]);
        ChainRepository
            .link(EdgeKind::Generated, predecessor, successor)
            .await
            .unwrap();
        ChainRepository
            .link(EdgeKind::ClosedBy, successor, predecessor)
            .await
            .unwrap();
        ChainRepository
            .link(EdgeKind::Origin, successor, &references[0])
            .await
            .unwrap();
    }
    references
}

/// An owning run (role `None`) for `reference` — the chain-close archival's
/// target shape; `session_id` `None` mirrors the pre-D-part-3b runs.
async fn owning_run(reference: &str, session_id: Option<&str>) -> i64 {
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.to_string(),
            role: None,
            session_name: format!("{reference} owning agent"),
            opencode_session_id: session_id.map(str::to_string),
        })
        .await
        .unwrap()
        .db_id
}

/// Recording [`Herdr`] fake (mirrors tests/agent_integration.rs).
#[derive(Default)]
struct RecordingHerdr {
    opened: Vec<String>,
    opened_ids: Vec<String>,
    opened_in: Vec<HerdrWorkspaceId>,
    ensured: Vec<String>,
    workspaces: Vec<(String, HerdrWorkspaceId)>,
    closed: Vec<HerdrTabId>,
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

    fn archive_session(&mut self, session_name: &str) {
        self.archived.push(session_name.to_string());
    }
}

/// The live-spawn app: the flag ON with the OpenCode endpoint pointed at a
/// dead port — any real adapter call fails fast, so the fail-soft tests stay
/// hermetic (no live server, no flaky port races).
fn app_live_spawn() -> Application {
    app::testing::configure()
        .with_env("KANBYTE_LIVE_SPAWN", "true")
        .with_env("OPENCODE_API_URL", "http://127.0.0.1:1")
        .create()
}

/// The flag-off app: the canary pair for the L5 gate — the spawn gate is
/// OFF, and the OpenCode endpoint is dead, so any spawn that ran anyway
/// would fail and leave an `agent_spawn_failed` event.
fn app_flag_off_dead_port() -> Application {
    app::testing::configure()
        .with_env("KANBYTE_LIVE_SPAWN", "false")
        .with_env("OPENCODE_API_URL", "http://127.0.0.1:1")
        .create()
}

/// A Tasks ticket at the given title (the stage Go spawns for).
async fn tasks_ticket(title: &str) -> String {
    TicketRepository
        .create(NewTicket {
            title: title.to_string(),
            description: "the spawn test's ticket".to_string(),
            stage: app::domain::Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap()
        .reference
}

/// The L2 sequence end-to-end on fakes: the previous stage's sub-agents
/// archive first (nothing to archive here — a chain root), the owning session
/// is created and renamed, the owning run + tab are minted, the stage roster
/// spawns on its own tabs, and the stage prompt reaches the owning session
/// behind the connection header.
#[laravel::test]
async fn spawn_for_stage_mints_the_owning_run_roster_and_prompt(_app: Application) {
    StagePromptStore::new().seed_if_empty().await.unwrap();
    let reference = tasks_ticket("refresh token auth refactor").await;
    let service = LiveSpawnService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    service
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    // R1 — acceptance: the owning session renamed, the owning run persisted
    // with its session id, the tab attached.
    assert_eq!(
        driver.renamed,
        [("ses_1".to_string(), "KB-1 refresh token auth".to_string())],
        "the short title is the ticket title's first words"
    );
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(runs.len(), 3, "the owning run + the two roster runs");
    assert_eq!(runs[0].role, None, "the owning run is the pairing record");
    assert_eq!(runs[0].session_name, "KB-1 refresh token auth");
    assert_eq!(
        runs[0].opencode_session_id.as_deref(),
        Some("ses_1"),
        "the owning run records its session id (R7/R8 targeting)"
    );
    assert!(runs[0].herdr_tab.is_some());

    // R2/R3 — the Tasks roster: builder + reviewer, each on its own tab in
    // roster order just after the owner's, builder on default thinking and
    // the reviewer on high (the test node's high-available default).
    assert_eq!(driver.spawned.len(), 2);
    let (builder_parent, builder_title, builder_thinking) = &driver.spawned[0];
    let (reviewer_parent, reviewer_title, reviewer_thinking) = &driver.spawned[1];
    assert_eq!(builder_parent, "ses_1", "the roster spawns under the owning session");
    assert_eq!(reviewer_parent, "ses_1");
    assert!(
        builder_title.starts_with("KB-1 TASK-BUILDER "),
        "roster order: the builder first — {builder_title}"
    );
    assert!(
        reviewer_title.starts_with("KB-1 TASK-REVIEWER "),
        "the reviewer second — {reviewer_title}"
    );
    assert_eq!(*builder_thinking, ThinkingLevel::Default, "builders run on default");
    assert_eq!(*reviewer_thinking, ThinkingLevel::High, "reviewers run on high");
    assert_eq!(herdr.opened.len(), 3, "the owner's tab + one per roster sub-agent");
    assert_eq!(herdr.opened[0], "KB-1 refresh token auth");
    assert_eq!(
        herdr.opened_ids,
        ["ses_1", "ses_2", "ses_3"],
        "each tab binds its OWN OpenCode session — the owner's, then each sub-agent's"
    );

    // add-herdr-ticket-workspaces: the ticket's workspace is ensured and
    // EVERY tab — the owner's and the roster's — lands inside it (one
    // workspace per reference; the Go sequence/gates are unchanged).
    assert!(
        herdr.ensured.iter().all(|ensured_ref| ensured_ref == &reference),
        "every ensure targets the ticket reference: {:?}",
        herdr.ensured
    );
    assert_eq!(
        herdr.workspaces.len(),
        1,
        "ONE workspace for the reference — never a second"
    );
    assert!(
        herdr.opened_in.iter().all(|workspace| *workspace == herdr.opened_in[0]),
        "the owning + roster tabs all carry the ticket's workspace handle: {:?}",
        herdr.opened_in
    );

    // R5 — the stage prompt, behind the connection header (L6).
    assert_eq!(driver.prompted.len(), 1);
    let (session_id, prompt) = &driver.prompted[0];
    assert_eq!(session_id, "ses_1", "the prompt goes to the OWNING session");
    assert!(
        prompt.starts_with("You are the owning KanByte agent for ticket KB-1."),
        "the header names the ticket: {prompt}"
    );
    let stage_prompt = StagePromptStore::new()
        .current(app::domain::Stage::Tasks)
        .await
        .unwrap()
        .unwrap();
    assert!(
        prompt.ends_with(&stage_prompt.content),
        "the stage prompt follows the header"
    );

    // Heartbeat guidance (review finding round 2 — agent-integration R6):
    // the header carries the owning run's id + heartbeat endpoint and the
    // roster run ids, matching the runs actually persisted — without them
    // the supervisor sweep would mark every spawned run stalled after the
    // heartbeat timeout.
    let api_base = laravel::config()
        .section::<app::config::services::Kanbyte>()
        .api_base_url
        .clone();
    let owning_id = runs[0].db_id;
    assert!(
        prompt.contains(&format!(
            "Your AgentRun id is {owning_id}. While working, keep it active: POST {api_base}/agent-runs/{owning_id}/heartbeat every couple of minutes."
        )),
        "the header tells the agent how to heartbeat its run: {prompt}"
    );
    let roster_ids: Vec<String> = runs[1..].iter().map(|run| run.db_id.to_string()).collect();
    assert_eq!(roster_ids.len(), 2);
    assert!(
        prompt.contains(&format!(
            "Stage roster runs: {} — the supervisor tracks these too; heartbeat them as you drive them.",
            roster_ids.join(", ")
        )),
        "the header lists the roster run ids: {prompt}"
    );

    // The events: the rename + one spawn per roster sub-agent.
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    let kinds: Vec<&str> = events.iter().map(|event| event.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["sub_agent_renamed", "sub_agent_spawned", "sub_agent_spawned"],
        "the acceptance + roster events, in order"
    );
}

/// The review finding's closure: the spawn core self-heals an unseeded prompt
/// store — a fresh install's first Go seeds the stage prompts lazily (the
/// seeder has no boot hook) and the stage prompt still reaches the owning
/// session behind the header.
#[laravel::test]
async fn spawn_self_heals_an_unseeded_prompt_store(_app: Application) {
    // Deliberately NO seed_if_empty: the store starts empty — the fresh-install
    // state the review found.
    let reference = tasks_ticket("fresh install").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(driver.prompted.len(), 1, "the stage prompt was delivered");
    assert!(
        driver.prompted[0]
            .1
            .starts_with("You are the owning KanByte agent for ticket KB-1."),
        "the header still names the ticket"
    );
    let stage_prompt = StagePromptStore::new()
        .current(app::domain::Stage::Tasks)
        .await
        .unwrap()
        .unwrap();
    assert!(
        driver.prompted[0].1.ends_with(&stage_prompt.content),
        "the lazily seeded stage prompt follows the header"
    );
    assert_eq!(
        StagePromptStore::new().seed_if_empty().await.unwrap(),
        0,
        "the lazy seed left nothing more to seed"
    );
}

/// The roster's agent-chosen names come from the fixed pool and are distinct
/// per role (the reference seeds the pick — determinism lives in the unit
/// tests; here the contract is pool membership).
#[laravel::test]
async fn roster_names_come_from_the_pool(_app: Application) {
    StagePromptStore::new().seed_if_empty().await.unwrap();
    let reference = tasks_ticket("pool check").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    let pool = ["ada", "bo", "cod", "fin", "gap", "hop", "ivy", "jot"];
    let mut names = Vec::new();
    for (_parent, title, _thinking) in &driver.spawned {
        let name = title.split_once(' ').unwrap().1.rsplit_once(' ').unwrap().1;
        assert!(pool.contains(&name), "{name} is not a pool name");
        names.push(name.to_string());
    }
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "one name per role");
}

/// L5 — the flag off: `try_spawn` is a no-op. The dead-port canary proves
/// it — had the spawn run, `create_session` would have failed and left an
/// `agent_spawn_failed` event.
#[laravel::test(app = app_flag_off_dead_port)]
async fn try_spawn_is_a_noop_while_the_flag_is_off(_app: Application) {
    let reference = tasks_ticket("flag off").await;

    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    assert!(
        AgentRunRepository.for_ticket(&reference).await.unwrap().is_empty(),
        "no run was minted"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    assert!(
        !events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "no spawn was attempted"
    );
}

/// L4 — the guard: a ticket that already has runs skips the spawn even with
/// the flag on (a retried Go never duplicates a roster). The dead port is
/// the canary again — reaching the adapter would have failed the spawn.
#[laravel::test(app = app_live_spawn)]
async fn try_spawn_skips_a_ticket_that_already_has_runs(_app: Application) {
    let reference = tasks_ticket("already spawned").await;
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.clone(),
            role: None,
            session_name: format!("{reference} pre-existing"),
            opencode_session_id: None,
        })
        .await
        .unwrap();

    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(runs.len(), 1, "the guard skipped the spawn");
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    assert!(
        !events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "the guard fired before the adapter was built"
    );
}

/// L7 — fail-soft: with the flag on and the OpenCode server down, the spawn
/// fails but `try_spawn` returns Ok and audits an `agent_spawn_failed` event
/// on the ticket; no run is minted.
#[laravel::test(app = app_live_spawn)]
async fn a_failed_spawn_is_audited_not_propagated(_app: Application) {
    let reference = tasks_ticket("server down").await;

    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    assert!(
        AgentRunRepository.for_ticket(&reference).await.unwrap().is_empty(),
        "the failed spawn minted nothing"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    let failures: Vec<_> = events
        .iter()
        .filter(|event| event.kind == "agent_spawn_failed")
        .collect();
    assert_eq!(failures.len(), 1, "the failure is audited exactly once");
    assert!(
        failures[0].detail.contains("live spawn failed"),
        "{}",
        failures[0].detail
    );
    assert_eq!(failures[0].actor_channel(), Some(Actor::Auto));
}

/// L7 at the HTTP layer: Go with the flag on and the OpenCode server down
/// STILL returns 200 — the transition stands, the failure is audited on the
/// ticket instead of failing the request.
#[laravel::test(app = app_live_spawn)]
async fn go_returns_ok_when_the_live_spawn_fails(app: Application) {
    app.post("/api/tickets")
        .json(serde_json::json!({ "title": "fail-soft work", "description": "the go fail-soft test" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-2/create-tasks").await.assert_ok();

    // The Tasks ticket's Go: the transition commits, the spawn fails against
    // the dead port, the request stands.
    app.post("/api/tickets/KB-3/go")
        .await
        .assert_ok()
        .assert_json(serde_json::json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));

    assert!(
        AgentRunRepository.for_ticket("KB-3").await.unwrap().is_empty(),
        "the failed spawn minted no run"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for("KB-3")
        .await
        .unwrap();
    assert!(
        events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "the failure is audited on the ticket"
    );
}

/// L1/L5 at the HTTP layer with the flag OFF (the test default): Go is state
/// machine + event only — the ticket goes in-progress, no run is minted, and
/// no spawn event exists.
#[laravel::test]
async fn go_without_the_flag_is_state_machine_only(app: Application) {
    app.post("/api/tickets")
        .json(serde_json::json!({ "title": "offline work", "description": "the go flag-off test" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-2/create-tasks").await.assert_ok();

    app.post("/api/tickets/KB-3/go")
        .await
        .assert_ok()
        .assert_json(serde_json::json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));

    assert!(
        AgentRunRepository.for_ticket("KB-3").await.unwrap().is_empty(),
        "the flag-off Go minted no run"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for("KB-3")
        .await
        .unwrap();
    assert!(events.iter().any(|event| event.kind == "stage_triggered"));
    assert!(
        !events
            .iter()
            .any(|event| event.kind == "sub_agent_spawned" || event.kind == "agent_spawn_failed"),
        "no spawn was attempted"
    );
}

/// add-agent-lifecycle-archive task 3 — chain close archives EVERY executed
/// ticket's owning session (the spec's revision of the brief's singular
/// phrasing: each stage's Go mints its OWN owning session, and R4 deliberately
/// preserves predecessor owning agents through stage advance). One
/// `owning_session_archived` event per archived session on THAT ticket's
/// History, with the transition's actor; the run is stamped `Completed` (the
/// D3 local record).
#[laravel::test]
async fn chain_close_archives_every_executed_tickets_owning_session(_app: Application) {
    let references = chain_of(vec![
        Stage::Brief,
        Stage::Spec,
        Stage::Tasks,
        Stage::Review,
        Stage::Test,
    ])
    .await;
    assert_eq!(references, ["KB-1", "KB-2", "KB-3", "KB-4", "KB-5"]);
    owning_run("KB-3", Some("ses_owner_3")).await;
    owning_run("KB-4", Some("ses_owner_4")).await;
    owning_run("KB-5", Some("ses_owner_5")).await;
    let mut driver = RecordingDriver::default();

    let archived = LiveSpawnService::new()
        .archive_chain_owning_sessions_with(&mut driver, "KB-5", Actor::OverseerAgent)
        .await
        .unwrap();

    assert_eq!(archived, 3, "the Tasks + Review + Test owning sessions archive");
    assert_eq!(
        driver.archived,
        [
            "ses_owner_3".to_string(),
            "ses_owner_4".to_string(),
            "ses_owner_5".to_string()
        ],
        "chain order — every executed ticket's owning session, not just the last"
    );
    let events = app::application::event_log::EventLogService::new();
    for reference in ["KB-3", "KB-4", "KB-5"] {
        let run = AgentRunRepository
            .for_ticket(reference)
            .await
            .unwrap()
            .into_iter()
            .find(|run| run.role.is_none())
            .unwrap();
        assert_eq!(
            run.status,
            RunStatus::Completed,
            "the local record stamps {reference}'s run (D3)"
        );
        let recorded = events.events_for(reference).await.unwrap();
        let owning: Vec<_> = recorded
            .iter()
            .filter(|event| event.kind == "owning_session_archived")
            .collect();
        assert_eq!(
            owning.len(),
            1,
            "one owning_session_archived event on {reference}'s History"
        );
        assert_eq!(
            owning[0].actor_channel(),
            Some(Actor::OverseerAgent),
            "the transition's actor is recorded"
        );
        assert!(
            owning[0].detail.contains(&format!("{reference} owning agent")),
            "the detail carries the session identity: {}",
            owning[0].detail
        );
    }
}

/// No owning runs (the flag-off / unspawned chain): chain close is a no-op —
/// no driver call, no stamp, no event.
#[laravel::test]
async fn chain_close_without_owning_runs_is_a_noop(_app: Application) {
    chain_of(vec![
        Stage::Brief,
        Stage::Spec,
        Stage::Tasks,
        Stage::Review,
        Stage::Test,
    ])
    .await;
    let mut driver = RecordingDriver::default();

    let archived = LiveSpawnService::new()
        .archive_chain_owning_sessions_with(&mut driver, "KB-5", Actor::Auto)
        .await
        .unwrap();

    assert_eq!(archived, 0);
    assert!(driver.archived.is_empty());
    let events = app::application::event_log::EventLogService::new();
    for reference in ["KB-3", "KB-4", "KB-5"] {
        assert!(
            events
                .events_for(reference)
                .await
                .unwrap()
                .iter()
                .all(|event| event.kind != "owning_session_archived"),
            "nothing was archived on {reference}"
        );
    }
}

/// D4 per-session fail-soft + D3 idempotency: a failed archive is warned and
/// the REMAINING sessions are still attempted; the failed run stays un-stamped
/// (a retry re-attempts it), the archived run is `Completed` (a retry never
/// re-archives it), and the events stand exactly once — no failure event.
#[laravel::test]
async fn chain_close_is_fail_soft_per_session_and_retries_never_re_archive(_app: Application) {
    chain_of(vec![Stage::Tasks, Stage::Review, Stage::Test]).await;
    owning_run("KB-2", Some("ses_a")).await;
    owning_run("KB-3", Some("ses_b")).await;
    let mut driver = SelectiveFailDriver {
        fail_on: vec!["ses_a".to_string()],
        ..Default::default()
    };
    let service = LiveSpawnService::new();
    let events = app::application::event_log::EventLogService::new();

    let archived = service
        .archive_chain_owning_sessions_with(&mut driver, "KB-3", Actor::Auto)
        .await
        .unwrap();
    assert_eq!(archived, 1, "the failed session doesn't block the rest");
    assert_eq!(
        driver.attempts,
        ["ses_a".to_string(), "ses_b".to_string()],
        "the remaining session is still attempted"
    );
    assert_eq!(driver.archived, ["ses_b".to_string()]);

    let runs = AgentRunRepository.for_ticket("KB-2").await.unwrap();
    assert_eq!(
        runs[0].status,
        RunStatus::Active,
        "the failed archive left the run un-stamped"
    );
    let runs = AgentRunRepository.for_ticket("KB-3").await.unwrap();
    assert_eq!(runs[0].status, RunStatus::Completed);
    assert_eq!(
        events
            .events_for("KB-3")
            .await
            .unwrap()
            .iter()
            .filter(|event| event.kind == "owning_session_archived")
            .count(),
        1
    );
    assert!(
        events
            .events_for("KB-2")
            .await
            .unwrap()
            .iter()
            .all(|event| event.kind != "owning_session_archived"),
        "no event for the failed archive (D4 — no failure event)"
    );

    // The retried chain close: only the un-stamped run is re-attempted; the
    // archived one is skipped (D3), and no event duplicates.
    let archived = service
        .archive_chain_owning_sessions_with(&mut driver, "KB-3", Actor::Auto)
        .await
        .unwrap();
    assert_eq!(archived, 0);
    assert_eq!(
        driver.attempts,
        ["ses_a".to_string(), "ses_b".to_string(), "ses_a".to_string()],
        "the retry re-attempts only the un-stamped run"
    );
    assert_eq!(
        events
            .events_for("KB-3")
            .await
            .unwrap()
            .iter()
            .filter(|event| event.kind == "owning_session_archived")
            .count(),
        1,
        "no duplicate event"
    );
}

/// A pre-D-part-3b owning run (no session id): skipped quietly — no driver
/// call, no stamp, no event.
#[laravel::test]
async fn an_owning_run_without_a_session_is_skipped_quietly(_app: Application) {
    chain_of(vec![Stage::Tasks, Stage::Test]).await;
    owning_run("KB-2", None).await;
    let mut driver = RecordingDriver::default();

    let archived = LiveSpawnService::new()
        .archive_chain_owning_sessions_with(&mut driver, "KB-2", Actor::Auto)
        .await
        .unwrap();

    assert_eq!(archived, 0);
    assert!(driver.archived.is_empty());
    let runs = AgentRunRepository.for_ticket("KB-2").await.unwrap();
    assert_eq!(
        runs[0].status,
        RunStatus::Active,
        "nothing was archived — nothing stamped"
    );
}

/// The chain-close glue never fails the committed test-outcome transition
/// (D4 at the HTTP layer): with the OpenCode server down, the Done ticket is
/// still born and the request stands — the failure is warned, never raised,
/// and no failure event is recorded (archival is cleanup, not the
/// transition's payload).
#[laravel::test(app = app_live_spawn)]
async fn test_outcome_advance_stands_when_the_chain_close_archive_fails(app: Application) {
    let test_ref = TicketRepository
        .create(NewTicket {
            title: "final test".to_string(),
            description: "the chain-close fail-soft test".to_string(),
            stage: Stage::Test,
            tags: vec![],
        })
        .await
        .unwrap()
        .reference;
    owning_run(&test_ref, Some("ses_dead_port")).await;

    app.post(format!("/api/tickets/{test_ref}/test-outcome"))
        .json(serde_json::json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(serde_json::json!({ "ticket": { "stage": "done", "status": "done" } }));

    let runs = AgentRunRepository.for_ticket(&test_ref).await.unwrap();
    let run = runs.into_iter().find(|run| run.role.is_none()).unwrap();
    assert_eq!(
        run.status,
        RunStatus::Active,
        "the failed archive left the run un-stamped (a retry re-attempts it)"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for(&test_ref)
        .await
        .unwrap();
    assert!(
        !events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "no failure event — archival is cleanup, not the transition's payload (D4)"
    );
    assert!(
        events.iter().any(|event| event.kind == "ticket_closed"),
        "the transition's own events stand"
    );
}

// --- add-agent-registry task 4.3: the Go-time pin chain (D3) ----------------
//
// The chain: the ticket's assigned agent's pin → `agent.default_assigned`'s
// pin → the global `opencode_model` setting → the server default. Hermetic by
// construction — `resolve_model_pin` reads the stores and returns the pin; no
// driver, no spawn, no OpenCode server is ever touched (owner guardrail: no
// live agents from test activity).

fn registry_entry(name: &str, model: Option<&str>) -> AgentRegistryEntry {
    AgentRegistryEntry {
        name: name.to_string(),
        role: "the test agent".to_string(),
        model: model.map(str::to_string),
        icon: None,
        enabled: true,
    }
}

/// The tier-4 app: the global model env tier cleared (a blank env value reads
/// as unset — the framework filters blanks), so an unconfigured ticket
/// resolves to NO pin at all: the server default.
fn app_no_global_model() -> Application {
    app::testing::configure().with_env("OPENCODE_MODEL", "").create()
}

/// Tier 4 — nothing configured anywhere: no pin, the server default applies.
#[laravel::test(app = app_no_global_model)]
async fn the_pin_chain_falls_through_to_the_server_default(_app: Application) {
    let reference = tasks_ticket("unconfigured pin").await;
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&reference).await.unwrap(),
        None,
        "no assignment, no default, no global model ⇒ the server default"
    );
}

/// Tier 3 — the global `opencode_model` setting carries an unassigned ticket.
#[laravel::test]
async fn the_global_model_tier_covers_an_unassigned_ticket(_app: Application) {
    SettingsService::new()
        .set(SettingKey::OpencodeModel, "global/model", Actor::HumanUi)
        .await
        .unwrap();
    let reference = tasks_ticket("global pin").await;
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&reference).await.unwrap(),
        Some("global/model".to_string())
    );
}

/// Tier 2 — `agent.default_assigned` names a registry agent with a pin: it
/// beats the global tier for every unassigned ticket.
#[laravel::test]
async fn the_default_assigned_tier_beats_the_global_tier(_app: Application) {
    let agents = SqliteAgentRepository;
    agents
        .create(&registry_entry("bo", Some("provider/default-model")))
        .await
        .unwrap();
    SettingsService::new()
        .set(SettingKey::AgentDefaultAssigned, "bo", Actor::HumanUi)
        .await
        .unwrap();
    SettingsService::new()
        .set(SettingKey::OpencodeModel, "global/model", Actor::HumanUi)
        .await
        .unwrap();

    let reference = tasks_ticket("default pin").await;
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&reference).await.unwrap(),
        Some("provider/default-model".to_string()),
        "the default assigned agent's pin fronts the global tier"
    );
}

/// Tier 1 — the ticket's assigned agent's pin beats both the default and the
/// global tier.
#[laravel::test]
async fn the_assigned_agents_pin_wins(_app: Application) {
    let agents = SqliteAgentRepository;
    agents
        .create(&registry_entry("ada", Some("provider/assigned-model")))
        .await
        .unwrap();
    agents
        .create(&registry_entry("bo", Some("provider/default-model")))
        .await
        .unwrap();
    let settings = SettingsService::new();
    settings
        .set(SettingKey::AgentDefaultAssigned, "bo", Actor::HumanUi)
        .await
        .unwrap();
    settings
        .set(SettingKey::OpencodeModel, "global/model", Actor::HumanUi)
        .await
        .unwrap();

    let reference = tasks_ticket("assigned pin").await;
    TicketRepository
        .set_assigned_agent(&reference, Some("ada".to_string()))
        .await
        .unwrap();
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&reference).await.unwrap(),
        Some("provider/assigned-model".to_string()),
        "the assigned agent's pin is the first tier"
    );
}

/// The documented fall-throughs: an assigned agent WITHOUT a pin, an assigned
/// name the registry no longer carries (removed later — no FK, D3), and an
/// unknown assignment all degrade to the next tier instead of failing.
#[laravel::test]
async fn missing_pins_and_removed_agents_fall_through(_app: Application) {
    let agents = SqliteAgentRepository;
    agents.create(&registry_entry("cod", None)).await.unwrap();
    agents
        .create(&registry_entry("bo", Some("provider/default-model")))
        .await
        .unwrap();
    SettingsService::new()
        .set(SettingKey::AgentDefaultAssigned, "bo", Actor::HumanUi)
        .await
        .unwrap();

    // An assigned agent with no pin ⇒ the default tier.
    let pinless = tasks_ticket("pinless assign").await;
    TicketRepository
        .set_assigned_agent(&pinless, Some("cod".to_string()))
        .await
        .unwrap();
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&pinless).await.unwrap(),
        Some("provider/default-model".to_string())
    );

    // An assignment naming a name the registry no longer carries ⇒ the default
    // tier (the removal degrades the assignment, D3).
    agents
        .create(&registry_entry("fin", Some("provider/gone-model")))
        .await
        .unwrap();
    let ghost = tasks_ticket("ghost assign").await;
    TicketRepository
        .set_assigned_agent(&ghost, Some("fin".to_string()))
        .await
        .unwrap();
    agents.remove("fin").await.unwrap();
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&ghost).await.unwrap(),
        Some("provider/default-model".to_string()),
        "a removed agent's assignment degrades to the next tier"
    );

    // An assignment the registry never carried ⇒ the default tier.
    let never = tasks_ticket("never assign").await;
    TicketRepository
        .set_assigned_agent(&never, Some("not-registered".to_string()))
        .await
        .unwrap();
    assert_eq!(
        LiveSpawnService::new().resolve_model_pin(&never).await.unwrap(),
        Some("provider/default-model".to_string())
    );
}
