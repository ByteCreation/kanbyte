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
use app::application::stage_prompts::StagePromptStore;
use app::domain::{Actor, Herdr, HerdrTabId, SessionDriver, SessionDriverError, SessionId, ThinkingLevel};
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

/// Recording [`SessionDriver`] fake (mirrors tests/agent_integration.rs).
#[derive(Default)]
struct RecordingDriver {
    renamed: Vec<(String, String)>,
    prompted: Vec<(String, String)>,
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

    async fn archive_session(&mut self, _session: &SessionId) -> Result<(), SessionDriverError> {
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

/// Recording [`Herdr`] fake (mirrors tests/agent_integration.rs).
#[derive(Default)]
struct RecordingHerdr {
    opened: Vec<String>,
    closed: Vec<HerdrTabId>,
    archived: Vec<String>,
    next_tab_id: u64,
}

impl Herdr for RecordingHerdr {
    fn open_tab(&mut self, session_name: &str) -> HerdrTabId {
        self.opened.push(session_name.to_string());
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
