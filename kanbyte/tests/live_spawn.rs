//! add-live-agent-spawn gate tests: the L2 spawn sequence (generic core with
//! fake adapters), the `KANBYTE_LIVE_SPAWN` flag gate (L5), the roster-context
//! guard (L4 — close-e2e-flow-divergences D2), the fail-soft audit contract
//! (L7), and the Go handler's wiring (the request never fails on a spawn
//! failure).
//!
//! The fail-soft tests point the `opencode_api_url` file entry at a dead
//! port: the real reqwest adapter fails fast on connection refused, so the
//! tests stay hermetic without a live OpenCode server (and never reach one).
//! The settings env tier is retired (add-file-driven-config D4), so the
//! fixtures ride the FILE tier — `configure_with_conf`'s scratch kanbyte.env.

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::live_spawn::LiveSpawnService;
use app::application::settings::SettingsService;
use app::application::stage_prompts;
use app::domain::{
    Actor, AgentRegistryEntry, AgentRepository, AgentRun, Herdr, HerdrTabId, HerdrWorkspaceId, Roster, RosterKey,
    RunStatus, SessionDriver, SessionDriverError, SessionId, SettingKey, Stage, StandardRoster, SubAgentRole,
    ThinkingLevel, owning_session_name,
};
use app::infra::herdr::RealHerdr;
use app::infra::sqlite::agent_registry::SqliteAgentRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::sub_agents::{NewSubAgent, SubAgentRepository};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — the two HTTP-layer Go tests create tickets.
#[path = "essential_config/support.rs"]
mod essential_config;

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

    async fn session_available(&mut self, _session: &SessionId) -> bool {
        true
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

/// An owning run (role `None`) for `reference` — the Done-close archival's
/// target shape; `session_id` `None` mirrors the pre-D-part-3b runs.
async fn owning_run(reference: &str, session_id: Option<&str>) -> i64 {
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.to_string(),
            role: None,
            session_name: owning_session_name(reference),
            opencode_session_id: session_id.map(str::to_string),
        })
        .await
        .unwrap()
        .db_id
}

/// The ticket's LIFETIME owning agent for the Done close (align-agent-lifecycle
/// D1): the role-`None` run on the ticket itself WITH its herdr tab attached —
/// the owning-tab gap D3.2 closes.
async fn lifetime_owning_run(herdr: &mut RecordingHerdr, reference: &str, session_id: &str) {
    let session_name = owning_session_name(reference);
    let run = AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.to_string(),
            role: None,
            session_name: session_name.clone(),
            opencode_session_id: Some(session_id.to_string()),
        })
        .await
        .unwrap();
    let workspace = herdr.ensure_workspace(reference);
    let tab = herdr.open_tab_in_workspace(workspace, &session_name, session_id);
    AgentRunRepository.attach_herdr_tab(run.db_id, tab).await.unwrap();
}

/// A live sub-agent for `reference` (align-agent-lifecycle D3.1's target
/// shape): the paired `agent_runs` row (role + session + session id + herdr
/// tab) and the `sub_agents` archival row the roster leg consumes. `stage` is
/// the ticket's stage — the type element of the session name (add-session-
/// naming).
async fn live_sub_agent(
    herdr: &mut RecordingHerdr,
    reference: &str,
    stage: Stage,
    role: SubAgentRole,
    session_id: &str,
) {
    let session_name = StandardRoster::session_name(reference, stage, role);
    let run = AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.to_string(),
            role: Some(role),
            session_name: session_name.clone(),
            opencode_session_id: Some(session_id.to_string()),
        })
        .await
        .unwrap();
    let workspace = herdr.ensure_workspace(reference);
    let tab = herdr.open_tab_in_workspace(workspace, &session_name, session_id);
    AgentRunRepository.attach_herdr_tab(run.db_id, tab).await.unwrap();
    SubAgentRepository
        .create(NewSubAgent {
            ticket_reference: reference.to_string(),
            role,
            name: role.display_name().to_string(),
            session_name,
        })
        .await
        .unwrap();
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
    closed_workspaces: Vec<String>,
    archived: Vec<String>,
    /// Every herdr-side action in call order (align-agent-lifecycle D3.3's
    /// ordering assertion: the workspaces close AFTER the tabs are gone).
    actions: Vec<String>,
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
        self.actions.push(format!("close_tab:{}", tab.as_u64()));
        self.closed.push(tab);
    }

    fn close_workspace(&mut self, ticket_ref: &str) {
        self.actions.push(format!("close_workspace:{ticket_ref}"));
        self.closed_workspaces.push(ticket_ref.to_string());
    }

    fn archive_session(&mut self, session_name: &str) {
        self.actions.push(format!("archive_session:{session_name}"));
        self.archived.push(session_name.to_string());
    }
}

/// The live-spawn app: the flag ON with the OpenCode endpoint pointed at a
/// dead port — any real adapter call fails fast, so the fail-soft tests stay
/// hermetic (no live server, no flaky port races). File tier (D4): the
/// retired env tier no longer carries the flag, so both ride the scratch
/// kanbyte.env.
fn app_live_spawn() -> Application {
    app::testing::configure_with_conf("live_spawn = true\nopencode_api_url = http://127.0.0.1:1\n").create()
}

/// The flag-off app: the canary pair for the L5 gate — the spawn gate is
/// OFF, and the OpenCode endpoint is dead, so any spawn that ran anyway
/// would fail and leave an `agent_spawn_failed` event.
fn app_flag_off_dead_port() -> Application {
    app::testing::configure_with_conf("live_spawn = false\nopencode_api_url = http://127.0.0.1:1\n").create()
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

/// The retargeted L2 sequence end-to-end on fakes (align-agent-lifecycle D1):
/// the ticket's LIFETIME owning agent is resolved/lazily ensured on the ticket
/// ITSELF (one per ticket — it survives every stage transition), the owning run
/// + tab are minted, the stage's EXECUTE roster spawns on its own tabs under
/// the lifetime session, and the executed work's prompt (task 4.4
/// routing — the TASK-EXECUTOR execution brief) reaches the LIFETIME session
/// behind the connection header (carrying the lifetime run's id).
#[laravel::test]
async fn spawn_for_stage_mints_the_owning_run_roster_and_prompt(_app: Application) {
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
        [("ses_1".to_string(), "KB-1 Kanbyte".to_string())],
        "the owning session follows the session-naming format (add-session-naming)"
    );
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(runs.len(), 3, "the owning run + the two roster runs");
    assert_eq!(runs[0].role, None, "the owning run is the pairing record");
    assert_eq!(runs[0].session_name, "KB-1 Kanbyte");
    assert_eq!(
        runs[0].opencode_session_id.as_deref(),
        Some("ses_1"),
        "the owning run records its session id (R7/R8 targeting)"
    );
    assert!(runs[0].herdr_tab.is_some());

    // R2/R3 — the ExecuteTasks roster (Go on a Tasks ticket EXECUTES it —
    // align-agent-lifecycle D2): executor + executor-reviewer, each on its own
    // tab in roster order just after the owner's, the executor on default
    // thinking and the reviewer on high (the test node's high-available
    // default).
    assert_eq!(driver.spawned.len(), 2);
    let (builder_parent, builder_title, builder_thinking) = &driver.spawned[0];
    let (reviewer_parent, reviewer_title, reviewer_thinking) = &driver.spawned[1];
    assert_eq!(builder_parent, "ses_1", "the roster spawns under the lifetime session");
    assert_eq!(reviewer_parent, "ses_1");
    assert!(
        builder_title == "KB-1 Tasks TASK-EXECUTOR",
        "roster order: the executor first — {builder_title}"
    );
    assert!(
        reviewer_title == "KB-1 Tasks TASK-EXECUTOR-REVIEWER",
        "the executor-reviewer second — {reviewer_title}"
    );
    assert_eq!(*builder_thinking, ThinkingLevel::Default, "builders run on default");
    assert_eq!(*reviewer_thinking, ThinkingLevel::High, "reviewers run on high");
    assert_eq!(herdr.opened.len(), 3, "the owner's tab + one per roster sub-agent");
    assert_eq!(herdr.opened[0], "KB-1 Kanbyte");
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

    // R5 + task 4.4 work routing — the EXECUTED WORK's prompt (the stock
    // review brief — project_dir unset ⇒ stock), behind the connection header
    // (L6): Go on Tasks delivers the brief keyed to the stage the execution
    // PRODUCES (the Flow.drawio lane whose cell briefs TASK-EXECUTOR to
    // execute the todo items), to the LIFETIME session, which passes the work
    // to the execute roster's specialist.
    assert_eq!(driver.prompted.len(), 1);
    let (session_id, prompt) = &driver.prompted[0];
    assert_eq!(session_id, "ses_1", "the prompt goes to the OWNING session");
    assert!(
        prompt.starts_with("You are the owning Kanbyte agent for ticket KB-1."),
        "the header names the ticket: {prompt}"
    );
    let execution_prompt = stage_prompts::stock_prompt(app::domain::Stage::Review).replace("{ticket_ref}", &reference);
    assert!(
        prompt.ends_with(&execution_prompt),
        "the execution brief follows the header — {{ticket_ref}} substituted at delivery"
    );
    assert!(
        prompt.contains("TASK-EXECUTOR"),
        "the execution work is briefed to the TASK-EXECUTOR specialist, not the authoring pair: {prompt}"
    );
    assert!(
        prompt.contains("Brief the executor with the todo items"),
        "the prompt's routing passes the todo items to the executor FOR EXECUTION (task 4.4 — not the authoring brief): {prompt}"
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

/// Task 5.2 — the stock fallback can never 404: a fresh install (nothing
/// seeded — the retired DB store is gone; `project_dir` unset) delivers the
/// EMBEDDED stock brief behind the header on the first Go. The self-heal
/// seeding path is retired with the store.
#[laravel::test]
async fn the_stock_prompt_delivers_without_any_seeding(_app: Application) {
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
            .starts_with("You are the owning Kanbyte agent for ticket KB-1."),
        "the header still names the ticket"
    );
    let execution_prompt = stage_prompts::stock_prompt(app::domain::Stage::Review).replace("{ticket_ref}", &reference);
    assert!(
        driver.prompted[0].1.ends_with(&execution_prompt),
        "the embedded stock execution brief follows the header — {{ticket_ref}} substituted at delivery"
    );
}

/// An app with `project_dir` pointed at a scratch project directory carrying
/// a custom review prompt file (the project-file delivery fixture).
fn app_live_spawn_with_project_prompts() -> Application {
    let dir = std::env::temp_dir().join(format!("kanbyte-live-spawn-prompts-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("kanbyte/prompts")).unwrap();
    std::fs::write(
        dir.join("kanbyte/prompts/review.md"),
        "the custom execution brief for this project",
    )
    .unwrap();
    app::testing::configure_with_conf(&format!(
        "live_spawn = true\nopencode_api_url = http://127.0.0.1:1\nproject_dir = {}\n",
        dir.display()
    ))
    .create()
}

/// Task 5.2 — delivery resolves the PROJECT file when present: with
/// `project_dir` set and a custom review prompt file in the project, Go on
/// Tasks delivers the custom content behind the header (the stock fallback
/// never fires while a non-blank project file exists).
#[laravel::test(app = app_live_spawn_with_project_prompts)]
async fn the_project_prompt_file_is_delivered_when_present(_app: Application) {
    let reference = tasks_ticket("custom prompt").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(driver.prompted.len(), 1, "the stage prompt was delivered");
    let prompt = &driver.prompted[0].1;
    assert!(
        prompt.ends_with("the custom execution brief for this project"),
        "the project's review prompt file is delivered: {prompt}"
    );
    assert!(
        prompt.starts_with("You are the owning Kanbyte agent for ticket KB-1."),
        "the connection header still rides in front: {prompt}"
    );
}

/// An app with `project_dir` pointed at a scratch project directory carrying a
/// custom review prompt file that exercises EVERY prompt variable token
/// (refine-settings-ux-and-prompt-variables task 1.2): the delivery-known
/// `{ticket_ref}` + the runtime `{todo_id}` + the roster `{ROLE}` + an unknown
/// token.
fn app_live_spawn_with_variable_prompts() -> Application {
    let dir = std::env::temp_dir().join(format!("kanbyte-live-spawn-variables-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("kanbyte/prompts")).unwrap();
    std::fs::write(
        dir.join("kanbyte/prompts/review.md"),
        "Custom execution brief for {ticket_ref}.\n\
         Track each item: PATCH /api/todos/{todo_id}/status.\n\
         Roster naming: {ticket_ref} Review {ROLE}.\n\
         An unknown token {not_a_variable} passes through.",
    )
    .unwrap();
    app::testing::configure_with_conf(&format!(
        "live_spawn = true\nopencode_api_url = http://127.0.0.1:1\nproject_dir = {}\n",
        dir.display()
    ))
    .create()
}

/// Task 1.2 — the PROJECT-file source substitutes `{ticket_ref}` at delivery
/// (the real ref lands in the content) while the runtime `{todo_id}`, the
/// roster `{ROLE}`, and unknown `{tokens}` arrive LITERAL by design — the
/// hybrid mechanism (design.md item 1): only the delivery-known variable
/// substitutes, and the substitution applies to the resolved content
/// regardless of source.
#[laravel::test(app = app_live_spawn_with_variable_prompts)]
async fn the_project_prompt_substitutes_ticket_ref_and_keeps_the_other_tokens_literal(_app: Application) {
    let reference = tasks_ticket("variable prompts").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(driver.prompted.len(), 1, "the stage prompt was delivered");
    let prompt = &driver.prompted[0].1;
    let expected = "Custom execution brief for KB-1.\n\
Track each item: PATCH /api/todos/{todo_id}/status.\n\
Roster naming: KB-1 Review {ROLE}.\n\
An unknown token {not_a_variable} passes through.";
    assert!(
        prompt.ends_with(expected),
        "the project file's {{ticket_ref}} substituted at delivery, the rest literal: {prompt}"
    );
    assert!(
        !prompt.contains("{ticket_ref}"),
        "no literal {{ticket_ref}} survives delivery: {prompt}"
    );
    assert!(
        prompt.contains("{todo_id}") && prompt.contains("{ROLE}") && prompt.contains("{not_a_variable}"),
        "the runtime/roster/unknown tokens stay literal: {prompt}"
    );
}

/// An app with `project_dir` pointed at a scratch project directory carrying a
/// review prompt file WITH F1-A frontmatter (refine-settings-prompts-and-stage-
/// models task 2.5): the model rides the file, but delivery must STRIP the
/// frontmatter — the agent receives the body only.
fn app_live_spawn_with_frontmatter_prompt() -> Application {
    let dir = std::env::temp_dir().join(format!("kanbyte-live-spawn-frontmatter-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("kanbyte/prompts")).unwrap();
    std::fs::write(
        dir.join("kanbyte/prompts/review.md"),
        "---\nmodel: provider/frontmatter-model\n---\n\nCustom execution brief for {ticket_ref}.\nThe frontmatter must never reach the agent.",
    )
    .unwrap();
    app::testing::configure_with_conf(&format!(
        "live_spawn = true\nopencode_api_url = http://127.0.0.1:1\nproject_dir = {}\n",
        dir.display()
    ))
    .create()
}

/// Task 2.5 — delivery strips the frontmatter: a project file carrying F1-A
/// frontmatter delivers the CONTENT only (the frontmatter never reaches the
/// agent), composing with the landed {ticket_ref} substitution — content-only,
/// THEN substituted.
#[laravel::test(app = app_live_spawn_with_frontmatter_prompt)]
async fn the_delivered_prompt_strips_the_frontmatter(_app: Application) {
    let reference = tasks_ticket("frontmatter delivery").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(driver.prompted.len(), 1, "the stage prompt was delivered");
    let prompt = &driver.prompted[0].1;
    let expected = "Custom execution brief for KB-1.\nThe frontmatter must never reach the agent.";
    assert!(
        prompt.ends_with(expected),
        "the body delivers with {{ticket_ref}} substituted: {prompt}"
    );
    assert!(
        !prompt.contains("---") && !prompt.contains("model:") && !prompt.contains("provider/frontmatter-model"),
        "the frontmatter never reaches the agent: {prompt}"
    );
    assert!(
        !prompt.contains("{ticket_ref}"),
        "the substitution still applies to the stripped body: {prompt}"
    );
}

/// Task 1.2 — the STOCK source delivers the CONCRETE ref: the embedded stock
/// prompt carries `{ticket_ref}` (4× in the review brief), and delivery
/// substitutes it — the agent receives the real reference, never the token.
#[laravel::test]
async fn the_stock_prompt_delivers_the_concrete_ticket_ref(_app: Application) {
    let reference = tasks_ticket("stock variables").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(driver.prompted.len(), 1, "the stage prompt was delivered");
    let prompt = &driver.prompted[0].1;
    let expected = stage_prompts::stock_prompt(Stage::Review).replace("{ticket_ref}", &reference);
    assert!(
        prompt.ends_with(&expected),
        "the stock prompt's {{ticket_ref}} substituted at delivery: {prompt}"
    );
    assert!(
        !prompt.contains("{ticket_ref}"),
        "no literal {{ticket_ref}} survives delivery: {prompt}"
    );
    assert!(
        prompt.contains(&reference),
        "the concrete ref rides the delivered prompt: {prompt}"
    );
}

/// Task 4.4 routing — the author/reviewer split holds at every stage whose
/// roster defines both, hermetically on the two execute stages the Go test
/// above does not cover: Go on a Review ticket spawns the REVIEWER pair
/// (REVIEWER-BUILDER + REVIEWER-REVIEWER) and delivers the Test-keyed
/// execution brief — the lane whose cell briefs REVIEWER-BUILDER to evaluate
/// the executed work; Go on a Test ticket spawns the TEST pair (TEST-BUILDER
/// + TEST-REVIEWER) and delivers the Done-keyed execution brief — the lane
/// whose cell briefs TEST-BUILDER to run the tests. Both prompts reach the
/// LIFETIME session, which passes the work to the roster specialist.
#[laravel::test]
async fn go_on_review_and_test_tickets_routes_execution_to_the_execute_rosters(_app: Application) {
    let review_ref = stage_ticket(Stage::Review, "review execution").await; // KB-1
    let test_ref = stage_ticket(Stage::Test, "test execution").await; // KB-2
    let service = LiveSpawnService::new();

    // Go on the Review ticket: the REVIEWER pair spawns under the lifetime
    // session, and the Test-keyed execution brief routes the review work to
    // REVIEWER-BUILDER.
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    service
        .spawn_for_stage_with(&mut driver, &mut herdr, &review_ref, Actor::Auto)
        .await
        .unwrap();
    assert_eq!(
        driver.renamed,
        [("ses_1".to_string(), "KB-1 Kanbyte".to_string())],
        "the lifetime agent is resolved on the ticket"
    );
    let reviewer_spawns: Vec<_> = driver
        .spawned
        .iter()
        .filter(|(_, title, _)| title.starts_with("KB-1 Review REVIEWER-"))
        .collect();
    assert_eq!(
        reviewer_spawns.len(),
        2,
        "REVIEWER-BUILDER + REVIEWER-REVIEWER — the author/reviewer split holds at Review"
    );
    assert!(
        reviewer_spawns[0].1.contains("REVIEWER-BUILDER"),
        "{}",
        reviewer_spawns[0].1
    );
    assert!(
        reviewer_spawns[1].1.contains("REVIEWER-REVIEWER"),
        "{}",
        reviewer_spawns[1].1
    );
    assert_eq!(
        driver.prompted.len(),
        1,
        "the execution brief reaches the lifetime session"
    );
    assert_eq!(driver.prompted[0].0, "ses_1");
    let review_execution_prompt = stage_prompts::stock_prompt(Stage::Test).replace("{ticket_ref}", &review_ref);
    assert!(
        driver.prompted[0].1.ends_with(&review_execution_prompt),
        "the Test-keyed execution brief follows the header — {{ticket_ref}} substituted at delivery"
    );
    assert!(
        driver.prompted[0].1.contains("REVIEWER-BUILDER"),
        "the review execution work is briefed to the REVIEWER-BUILDER specialist (task 4.4): {}",
        driver.prompted[0].1
    );

    // Go on the Test ticket: the TEST pair + the Done-keyed execution brief
    // routing the test work to TEST-BUILDER.
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    service
        .spawn_for_stage_with(&mut driver, &mut herdr, &test_ref, Actor::Auto)
        .await
        .unwrap();
    let test_spawns: Vec<_> = driver
        .spawned
        .iter()
        .filter(|(_, title, _)| title.starts_with("KB-2 Test TEST-"))
        .collect();
    assert_eq!(
        test_spawns.len(),
        2,
        "TEST-BUILDER + TEST-REVIEWER — the author/reviewer split holds at Test"
    );
    assert!(test_spawns[0].1.contains("TEST-BUILDER"), "{}", test_spawns[0].1);
    assert!(test_spawns[1].1.contains("TEST-REVIEWER"), "{}", test_spawns[1].1);
    assert_eq!(driver.prompted.len(), 1);
    assert_eq!(driver.prompted[0].0, "ses_1");
    let test_execution_prompt = stage_prompts::stock_prompt(Stage::Done).replace("{ticket_ref}", &test_ref);
    assert!(
        driver.prompted[0].1.ends_with(&test_execution_prompt),
        "the Done-keyed execution brief follows the header — {{ticket_ref}} substituted at delivery"
    );
    assert!(
        driver.prompted[0].1.contains("TEST-BUILDER"),
        "the test execution work is briefed to the TEST-BUILDER specialist (task 4.4): {}",
        driver.prompted[0].1
    );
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

/// L4 — the guard, roster-context keyed AND liveness-aware (audit H3): a
/// ticket whose TARGET roster (the stage's Go roster — ExecuteTasks here)
/// already has LIVE sub-agents skips the spawn even with the flag on (a
/// retried Go never duplicates a roster). The dead port is the canary again —
/// reaching the adapter would have failed the spawn.
#[laravel::test(app = app_live_spawn)]
async fn try_spawn_skips_when_the_target_roster_already_has_runs(_app: Application) {
    let reference = tasks_ticket("already spawned").await;
    for role in StandardRoster::roles_for(RosterKey::ExecuteTasks) {
        let session_name = StandardRoster::session_name(&reference, Stage::Tasks, *role);
        AgentRunRepository
            .create(NewAgentRun {
                ticket_reference: reference.clone(),
                role: Some(*role),
                session_name: session_name.clone(),
                opencode_session_id: None,
            })
            .await
            .unwrap();
        SubAgentRepository
            .create(NewSubAgent {
                ticket_reference: reference.clone(),
                role: *role,
                name: role.display_name().to_string(),
                session_name,
            })
            .await
            .unwrap();
    }

    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(runs.len(), 2, "the guard skipped the spawn");
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    assert!(
        !events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "the guard fired before the adapter was built"
    );
}

/// L4, the other side of the swap (close-e2e-flow-divergences D2): LIVE
/// sub-agents from a DIFFERENT roster context — the Tasks ticket's authoring
/// pair, minted at create-tasks — do NOT block the Go roster. The dead port is
/// the canary: the guard lets the spawn through, the adapter fails against it,
/// and the failure is audited.
#[laravel::test(app = app_live_spawn)]
async fn try_spawn_does_not_skip_on_another_rosters_runs(_app: Application) {
    let reference = tasks_ticket("authored, not executed").await;
    for role in StandardRoster::roles_for(RosterKey::Tasks) {
        let session_name = StandardRoster::session_name(&reference, Stage::Tasks, *role);
        AgentRunRepository
            .create(NewAgentRun {
                ticket_reference: reference.clone(),
                role: Some(*role),
                session_name: session_name.clone(),
                opencode_session_id: None,
            })
            .await
            .unwrap();
        SubAgentRepository
            .create(NewSubAgent {
                ticket_reference: reference.clone(),
                role: *role,
                name: role.display_name().to_string(),
                session_name,
            })
            .await
            .unwrap();
    }

    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    assert!(
        events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "the guard let the spawn through — the dead port failed it"
    );
    assert_eq!(
        AgentRunRepository.for_ticket(&reference).await.unwrap().len(),
        2,
        "the failed spawn minted nothing beyond the authoring runs"
    );
}

/// L4, the liveness side of the guard (audit H3): ARCHIVED runs never block a
/// respawn — a ticket that stepped back to a stage it previously ran (rework)
/// respawns that stage's roster instead of no-oping on its retired rows. The
/// dead port is the canary: the guard lets the spawn through, the adapter
/// fails, and the failure is audited.
#[laravel::test(app = app_live_spawn)]
async fn archived_runs_never_block_a_respawn(_app: Application) {
    let reference = tasks_ticket("rework respawn").await;
    for role in StandardRoster::roles_for(RosterKey::ExecuteTasks) {
        let session_name = StandardRoster::session_name(&reference, Stage::Tasks, *role);
        AgentRunRepository
            .create(NewAgentRun {
                ticket_reference: reference.clone(),
                role: Some(*role),
                session_name: session_name.clone(),
                opencode_session_id: None,
            })
            .await
            .unwrap();
        SubAgentRepository
            .create(NewSubAgent {
                ticket_reference: reference.clone(),
                role: *role,
                name: role.display_name().to_string(),
                session_name,
            })
            .await
            .unwrap();
    }
    // The roster retires (the step-back archived it): the guard sees no LIVE
    // ExecuteTasks sub-agents, so the spawn is NOT skipped.
    for sub_agent in SubAgentRepository.live_for_ticket(&reference).await.unwrap() {
        SubAgentRepository.mark_archived(sub_agent.db_id).await.unwrap();
    }

    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    assert!(
        events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "the archived roster did not block the respawn — the dead port failed it"
    );
}

/// The same-ticket roster swap (close-e2e-flow-divergences D2; single-ticket
/// lifecycle): Go on a Tasks ticket whose AUTHORING pair is still live spawns
/// the ExecuteTasks pair AND archives the outgoing authoring pair BEFORE the
/// incoming roster lands — one rule for every outgoing roster context (the
/// previous stage's roster, the authoring pair, a rework's stale rosters).
#[laravel::test]
async fn go_on_an_authored_ticket_swaps_the_outgoing_roster_for_the_execute_pair(_app: Application) {
    let reference = tasks_ticket("authored then executed").await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();
    // The create-tasks authoring pair, still live (runs + tabs + sub-agent
    // rows — the shape try_spawn_for_tasks leaves behind).
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Tasks,
        SubAgentRole::TaskBuilder,
        "ses_authoring_builder",
    )
    .await;
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Tasks,
        SubAgentRole::TaskReviewer,
        "ses_authoring_reviewer",
    )
    .await;

    LiveSpawnService::new()
        .spawn_for_stage_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    // The incoming roster: the ExecuteTasks pair, under the lifetime session.
    let titles: Vec<&str> = driver.spawned.iter().map(|(_, title, _)| title.as_str()).collect();
    assert_eq!(
        titles,
        ["KB-1 Tasks TASK-EXECUTOR", "KB-1 Tasks TASK-EXECUTOR-REVIEWER"],
        "the execute pair spawns in roster order"
    );

    // The outgoing pair archived BEFORE the incoming roster lands: its
    // OpenCode sessions soft-archived through the driver, its runs' herdr
    // tabs cleared.
    assert_eq!(
        driver.archived,
        ["ses_authoring_builder", "ses_authoring_reviewer"],
        "the authoring pair's OpenCode sessions archived on the swap"
    );
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    let authoring_runs: Vec<_> = runs
        .iter()
        .filter(|run| {
            matches!(
                run.role,
                Some(SubAgentRole::TaskBuilder) | Some(SubAgentRole::TaskReviewer)
            )
        })
        .collect();
    assert_eq!(authoring_runs.len(), 2);
    assert!(
        authoring_runs.iter().all(|run| run.herdr_tab.is_none()),
        "the authoring runs' tabs cleared with the swap"
    );

    // The sub-agent rows: authoring stamped archived, execute pair live.
    let agents = SubAgentRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(agents.len(), 4, "authoring pair + execute pair");
    assert!(
        agents[..2].iter().all(|agent| agent.archived_at.is_some()),
        "the authoring rows stamped on the swap"
    );
    assert!(
        agents[2..].iter().all(|agent| agent.archived_at.is_none()),
        "the execute pair stays live"
    );

    // One SubAgentArchived event per outgoing sub-agent — the archival lands
    // BEFORE the incoming roster spawns (task 4.3), on the stage-advance detail.
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    let kinds: Vec<&str> = events.iter().map(|event| event.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "sub_agent_renamed",
            "sub_agent_archived",
            "sub_agent_archived",
            "sub_agent_spawned",
            "sub_agent_spawned"
        ],
        "acceptance + the authoring pair's swap archival + the execute pair"
    );
    assert!(
        events
            .iter()
            .all(|event| event.kind != "sub_agent_archived" || event.detail.contains("archived on stage advance")),
        "the swap tailors the archival line: {:?}",
        events.iter().map(|event| &event.detail).collect::<Vec<_>>()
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
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(serde_json::json!({ "title": "fail-soft work", "description": "the go fail-soft test" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();

    // The ticket's Go: the transition commits, the spawn fails against
    // the dead port, the request stands.
    app.post("/api/tickets/KB-1/go")
        .await
        .assert_ok()
        .assert_json(serde_json::json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));

    assert!(
        AgentRunRepository.for_ticket("KB-1").await.unwrap().is_empty(),
        "the failed spawn minted no run"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for("KB-1")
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
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(serde_json::json!({ "title": "offline work", "description": "the go flag-off test" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();

    app.post("/api/tickets/KB-1/go")
        .await
        .assert_ok()
        .assert_json(serde_json::json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));

    assert!(
        AgentRunRepository.for_ticket("KB-1").await.unwrap().is_empty(),
        "the flag-off Go minted no run"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for("KB-1")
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

/// add-agent-lifecycle-archive task 3 (single-ticket lifecycle) — the Done
/// close archives the ticket's LIFETIME owning session (the one `{ref} Kanbyte`
/// agent that survives every stage transition). One `owning_session_archived`
/// event on the ticket's History, with the transition's actor; the run is
/// stamped `Completed` (the D3 local record).
#[laravel::test]
async fn done_close_archives_the_tickets_owning_session(_app: Application) {
    let reference = stage_ticket(Stage::Test, "the closing ticket").await; // KB-1
    owning_run(&reference, Some("ses_owner")).await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let archived = LiveSpawnService::new()
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::OverseerAgent)
        .await
        .unwrap();

    assert_eq!(archived, 1, "the lifetime owning session archives");
    assert_eq!(driver.archived, ["ses_owner".to_string()]);
    let run = AgentRunRepository
        .for_ticket(&reference)
        .await
        .unwrap()
        .into_iter()
        .find(|run| run.role.is_none())
        .unwrap();
    assert_eq!(run.status, RunStatus::Completed, "the local record stamps the run (D3)");
    let events = app::application::event_log::EventLogService::new();
    let recorded = events.events_for(&reference).await.unwrap();
    let owning: Vec<_> = recorded
        .iter()
        .filter(|event| event.kind == "owning_session_archived")
        .collect();
    assert_eq!(
        owning.len(),
        1,
        "one owning_session_archived event on the ticket's History"
    );
    assert_eq!(
        owning[0].actor_channel(),
        Some(Actor::OverseerAgent),
        "the transition's actor is recorded"
    );
    assert!(
        owning[0].detail.contains(&owning_session_name(&reference)),
        "the detail carries the session identity: {}",
        owning[0].detail
    );
    // The ticket's workspace closes with it.
    assert_eq!(herdr.closed_workspaces, [reference]);
}

/// Nothing to archive (the flag-off / unspawned ticket): the Done close's
/// archival legs are no-ops — no driver call, no stamp, no event.
#[laravel::test]
async fn done_close_without_anything_to_archive_is_a_noop(_app: Application) {
    let reference = stage_ticket(Stage::Test, "nothing spawned").await; // KB-1
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let archived = LiveSpawnService::new()
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(archived, 0);
    assert!(driver.archived.is_empty());
    assert!(
        app::application::event_log::EventLogService::new()
            .events_for(&reference)
            .await
            .unwrap()
            .iter()
            .all(|event| event.kind != "owning_session_archived"),
        "nothing was archived"
    );
}

/// D4 per-item fail-soft + D3 idempotency: a failed archive is warned and the
/// REMAINING items are still attempted; the failed run stays un-stamped (a
/// retry re-attempts it), the archived run is `Completed` (a retry never
/// re-archives it), and the events stand exactly once — no failure event.
#[laravel::test]
async fn done_close_is_fail_soft_per_item_and_retries_never_re_archive(_app: Application) {
    let reference = stage_ticket(Stage::Tasks, "fail-soft close").await; // KB-1
    owning_run(&reference, Some("ses_a")).await;
    let mut driver = SelectiveFailDriver {
        fail_on: vec!["ses_a".to_string()],
        ..Default::default()
    };
    let mut herdr = RecordingHerdr::default();
    // A live sub-agent rides the same close — leg 1 (the roster) archives
    // before leg 2 (the owning session), so one failed item can't block the
    // other's leg.
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Tasks,
        SubAgentRole::TaskBuilder,
        "ses_sub",
    )
    .await;
    let service = LiveSpawnService::new();
    let events = app::application::event_log::EventLogService::new();

    // First close: the sub-agent's session archives, the owning session's
    // archive FAILS against the dead double.
    let archived = service
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();
    assert_eq!(archived, 0, "the failed owning session doesn't count");
    assert!(
        SubAgentRepository.live_for_ticket(&reference).await.unwrap().is_empty(),
        "the sub-agent leg stands despite the failed owning session"
    );
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    let owning = runs.iter().find(|run| run.role.is_none()).unwrap();
    assert_eq!(
        owning.status,
        RunStatus::Active,
        "the failed archive left the run un-stamped"
    );
    assert!(
        events
            .events_for(&reference)
            .await
            .unwrap()
            .iter()
            .all(|event| event.kind != "owning_session_archived"),
        "no event for the failed archive (D4 — no failure event)"
    );

    // The retried close (the server back): only the un-stamped owning run is
    // re-attempted; the archived sub-agent is skipped (D3), and no event
    // duplicates.
    driver.fail_on.clear();
    let archived = service
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();
    assert_eq!(archived, 1);
    assert_eq!(
        driver.attempts,
        ["ses_sub".to_string(), "ses_a".to_string(), "ses_a".to_string()],
        "the retry re-attempts only the un-stamped run"
    );
    assert_eq!(driver.archived, ["ses_sub".to_string(), "ses_a".to_string()]);
    let owning_events: Vec<_> = events
        .events_for(&reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "owning_session_archived")
        .collect();
    assert_eq!(owning_events.len(), 1, "no duplicate event");
}

/// A pre-D-part-3b owning run (no session id): skipped quietly — no driver
/// call, no stamp, no event.
#[laravel::test]
async fn an_owning_run_without_a_session_is_skipped_quietly(_app: Application) {
    let reference = stage_ticket(Stage::Tasks, "sessionless").await; // KB-1
    owning_run(&reference, None).await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    let archived = LiveSpawnService::new()
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(archived, 0);
    assert!(driver.archived.is_empty());
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(
        runs[0].status,
        RunStatus::Active,
        "nothing was archived — nothing stamped"
    );
}

/// Task 4.2 — Done full closure (align-agent-lifecycle D3; single-ticket
/// lifecycle): the Done close removes EVERY live agent of the ticket from
/// tab/group/OpenCode — every live stage roster on the one ticket (the final
/// stage's included: tab closed + handle cleared + session soft-archived), the
/// lifetime owning agent (tab + handle + session) — and closes the ticket's
/// workspace AFTER the tabs are gone. A retried Done close skips the completed
/// work: no re-archive, no duplicate events.
#[laravel::test]
async fn done_closes_every_roster_the_owning_agent_and_the_workspaces(_app: Application) {
    let reference = stage_ticket(Stage::Test, "the full closure").await; // KB-1
    assert_eq!(reference, "KB-1");
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    // The lifetime owning agent on the ticket itself (the lifetime model's
    // shape: one role-`None` run with its tab), plus live rosters across the
    // ticket's stages — the final stage's roster included (stage advance
    // archives only the OUTGOING roster, so Done close is what retires the
    // last one).
    lifetime_owning_run(&mut herdr, &reference, "ses_lifetime").await;
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Tasks,
        SubAgentRole::TaskBuilder,
        "ses_builder",
    )
    .await;
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Tasks,
        SubAgentRole::TaskExecutor,
        "ses_executor",
    )
    .await;
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Test,
        SubAgentRole::TestBuilder,
        "ses_test_builder",
    )
    .await;
    live_sub_agent(
        &mut herdr,
        &reference,
        Stage::Test,
        SubAgentRole::TestReviewer,
        "ses_test_reviewer",
    )
    .await;

    let service = LiveSpawnService::new();
    let archived = service
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    // Leg 2 — the lifetime owning agent: session soft-archived (never hard-
    // deleted), run stamped, one event on the ticket's History.
    assert_eq!(archived, 1, "the lifetime owning session archives");
    assert!(
        driver.archived.contains(&"ses_lifetime".to_string()),
        "the lifetime session soft-archives: {:?}",
        driver.archived
    );
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    let owning = runs.iter().find(|run| run.role.is_none()).unwrap();
    assert_eq!(owning.status, RunStatus::Completed, "the local record stamps the run");
    assert!(owning.herdr_tab().is_none(), "the owning tab's handle clears (D3.2)");
    let events = app::application::event_log::EventLogService::new();
    assert_eq!(
        events
            .events_for(&reference)
            .await
            .unwrap()
            .iter()
            .filter(|event| event.kind == "owning_session_archived")
            .count(),
        1
    );

    // Leg 1 — every live roster on the ticket: sessions soft-archived,
    // sub-agents marked, handles cleared, events on the ticket's History.
    for session in ["ses_builder", "ses_executor", "ses_test_builder", "ses_test_reviewer"] {
        assert!(
            driver.archived.contains(&session.to_string()),
            "{session} soft-archives: {:?}",
            driver.archived
        );
    }
    assert!(
        SubAgentRepository.live_for_ticket(&reference).await.unwrap().is_empty(),
        "the ticket's rosters leave the live set (D3.1)"
    );
    let recorded = events.events_for(&reference).await.unwrap();
    let archived_events: Vec<_> = recorded
        .iter()
        .filter(|event| event.kind == "sub_agent_archived")
        .collect();
    assert_eq!(
        archived_events.len(),
        4,
        "one SubAgentArchived event per sub-agent on the ticket"
    );
    assert!(
        archived_events
            .iter()
            .all(|event| event.detail.contains("archived at Done close")),
        "the detail marks the Done-close archival"
    );
    for run in AgentRunRepository.for_ticket(&reference).await.unwrap() {
        if run.role.is_some() {
            assert!(run.herdr_tab().is_none(), "the roster tab's handle clears");
        }
    }
    // Every agent's herdr tab closed (4 roster tabs + the owning tab).
    assert_eq!(herdr.closed.len(), 5, "every tab closes");
    for session_name in [
        "KB-1 Kanbyte",
        "KB-1 Tasks TASK-BUILDER",
        "KB-1 Tasks TASK-EXECUTOR",
        "KB-1 Test TEST-BUILDER",
        "KB-1 Test TEST-REVIEWER",
    ] {
        assert!(
            herdr.archived.contains(&session_name.to_string()),
            "the stateless label close covers {session_name}: {:?}",
            herdr.archived
        );
    }

    // Leg 3 — the ticket's workspace closes AFTER the tabs are gone (D3.3),
    // label-resolved by the ticket's reference.
    assert_eq!(
        herdr.closed_workspaces,
        ["KB-1"],
        "the ticket's workspace closes at Done"
    );
    let first_workspace = herdr
        .actions
        .iter()
        .position(|action| action.starts_with("close_workspace:"));
    let last_tab_action = herdr
        .actions
        .iter()
        .rposition(|action| action.starts_with("close_tab:") || action.starts_with("archive_session:"));
    assert!(
        last_tab_action
            .zip(first_workspace)
            .is_some_and(|(tabs, workspace)| tabs < workspace),
        "the workspace closes only after every tab is gone: {:?}",
        herdr.actions
    );

    // Idempotency — the retried Done close skips the completed work: no
    // re-archive, no duplicate events (the workspace leg re-runs by contract —
    // the real adapter's label lookup misses and no-ops).
    let archived = service
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();
    assert_eq!(archived, 0, "the Completed run is skipped");
    assert_eq!(driver.archived.len(), 5, "no session re-archives");
    assert_eq!(
        events
            .events_for(&reference)
            .await
            .unwrap()
            .iter()
            .filter(|event| event.kind == "sub_agent_archived")
            .count(),
        4,
        "no duplicate archival event"
    );
}

/// Task 4.2 — the workspace leg is scoped to the ticket (D3.3): tickets
/// outside the closing one keep their workspaces ("a non-Done ticket's
/// workspace remains untouched" — the spec's scenario).
#[laravel::test]
async fn done_close_leaves_other_tickets_workspaces_untouched(_app: Application) {
    // KB-1: the closing ticket; KB-2: a standalone ticket that stays open.
    let closing = stage_ticket(Stage::Test, "the closer").await;
    assert_eq!(closing, "KB-1");
    let outside = stage_ticket(Stage::Tasks, "outside the close").await;
    assert_eq!(outside, "KB-2");
    owning_run(&closing, Some("ses_only")).await;
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    LiveSpawnService::new()
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &closing, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(
        herdr.closed_workspaces,
        ["KB-1"],
        "only the closing ticket's workspace goes"
    );
    assert!(
        !herdr.closed_workspaces.contains(&outside),
        "the standalone ticket's workspace stays open"
    );
}

/// Task 4.2 — fail-soft per item (D3/D4): with herdr ABSENT (the real adapter
/// warns and no-ops on a missing binary), the OpenCode session archival is
/// STILL attempted — cleanup of what exists never depends on the organization
/// surface.
#[laravel::test]
async fn done_close_attempted_when_herdr_is_absent(_app: Application) {
    let reference = stage_ticket(Stage::Test, "absent herdr").await; // KB-1
    let mut driver = RecordingDriver::default();
    let mut herdr = RealHerdr::new("/nonexistent/herdr-binary");

    owning_run(&reference, Some("ses_own")).await;
    // A live sub-agent paired to its run (the roster leg's OpenCode side keys
    // off the run's session id); no tab — the herdr leg degrades anyway.
    let session_name = StandardRoster::session_name(&reference, Stage::Test, SubAgentRole::TestBuilder);
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.clone(),
            role: Some(SubAgentRole::TestBuilder),
            session_name: session_name.clone(),
            opencode_session_id: Some("ses_test".to_string()),
        })
        .await
        .unwrap();
    SubAgentRepository
        .create(NewSubAgent {
            ticket_reference: reference.clone(),
            role: SubAgentRole::TestBuilder,
            name: SubAgentRole::TestBuilder.display_name().to_string(),
            session_name,
        })
        .await
        .unwrap();

    let archived = LiveSpawnService::new()
        .archive_ticket_owning_sessions_with(&mut driver, &mut herdr, &reference, Actor::Auto)
        .await
        .unwrap();

    assert_eq!(archived, 1, "the owning session archives despite the absent herdr");
    assert!(
        driver.archived.contains(&"ses_own".to_string()),
        "the owning session's OpenCode archive stands: {:?}",
        driver.archived
    );
    assert!(
        driver.archived.contains(&"ses_test".to_string()),
        "the roster session's OpenCode archive stands: {:?}",
        driver.archived
    );
    assert!(
        SubAgentRepository.live_for_ticket(&reference).await.unwrap().is_empty(),
        "the Kanbyte-side roster archival stands"
    );
}

/// The Done-close glue never fails the committed test-outcome transition
/// (D4 at the HTTP layer): with the OpenCode server down, the ticket still
/// lands Done and the request stands — the failure is warned, never raised,
/// and no failure event is recorded (archival is cleanup, not the
/// transition's payload).
#[laravel::test(app = app_live_spawn)]
async fn test_outcome_advance_stands_when_the_done_close_archive_fails(app: Application) {
    let reference = stage_ticket(Stage::Test, "final test").await; // KB-1
    owning_run(&reference, Some("ses_dead_port")).await;

    app.post(format!("/api/tickets/{reference}/test-outcome"))
        .json(serde_json::json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(serde_json::json!({ "ticket": { "stage": "done", "status": "done" } }));

    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    let run = runs.into_iter().find(|run| run.role.is_none()).unwrap();
    assert_eq!(
        run.status,
        RunStatus::Active,
        "the failed archive left the run un-stamped (a retry re-attempts it)"
    );
    let events = app::application::event_log::EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap();
    assert!(
        !events.iter().any(|event| event.kind == "agent_spawn_failed"),
        "no failure event — archival is cleanup, not the transition's payload (D4)"
    );
    assert!(
        events.iter().any(|event| event.kind == "stage_triggered"),
        "the transition's own events stand"
    );
}

// --- align-agent-lifecycle: the lifetime ticket agent + all-stage rosters ---
//
// The lifetime model (D1/D2; single-ticket lifecycle): ONE owning agent per
// TICKET — created at brief time (or lazily ensured) — surviving every stage
// transition; every stage trigger spawns the diagram's roster in the ticket's
// ONE workspace and prompts the LIFETIME session. Hermetic: the generic cores
// are driven with the recording fakes (no live server, no herdr).

/// A ticket at the given stage with a descriptive title.
async fn stage_ticket(stage: Stage, title: &str) -> String {
    TicketRepository
        .create(NewTicket {
            title: title.to_string(),
            description: "the lifetime-agent test's ticket".to_string(),
            stage,
            tags: vec![],
        })
        .await
        .unwrap()
        .reference
}

/// Task 2.1 + task 4.4 routing — brief creation spawns the ticket's LIFETIME
/// owning agent (owning run on the ticket itself + session + tab) alongside
/// the BRIEF roster (BRIEF-REVIEWER), with NO prompt (the brief is not
/// green-lit yet). The 4.4 split: the lifetime agent ({ref} Kanbyte) owns,
/// coordinates, AND authors the opening Brief — BRIEF-REVIEWER is its
/// reviewer, so the Brief roster is the reviewer alone (no author pair).
#[laravel::test]
async fn brief_creation_spawns_the_lifetime_agent_and_brief_roster(_app: Application) {
    let brief_ref = stage_ticket(Stage::Brief, "lifetime work").await; // KB-1
    let service = LiveSpawnService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    service
        .spawn_at_brief_with(&mut driver, &mut herdr, &brief_ref, Actor::Auto)
        .await
        .unwrap();

    // The lifetime owning agent: session created + renamed on the ticket.
    assert_eq!(
        driver.renamed,
        [("ses_1".to_string(), "KB-1 Kanbyte".to_string())],
        "the lifetime agent is renamed to the ticket ref + ' Kanbyte' (add-session-naming)"
    );
    // The BRIEF roster: BRIEF-REVIEWER spawns under the lifetime session.
    assert_eq!(driver.spawned.len(), 1, "the BRIEF roster is one reviewer");
    assert!(
        driver.spawned[0].1 == "KB-1 Brief BRIEF-REVIEWER",
        "BRIEF-REVIEWER — {}",
        driver.spawned[0].1
    );
    assert_eq!(driver.spawned[0].0, "ses_1", "parented by the lifetime session");
    // NO prompt at brief creation (the brief is not green-lit yet).
    assert!(driver.prompted.is_empty(), "brief creation delivers no prompt");
    // The lifetime run (role None) + the BRIEF-REVIEWER run, both on the ticket.
    let runs = AgentRunRepository.for_ticket(&brief_ref).await.unwrap();
    assert_eq!(runs.len(), 2, "the lifetime run + the BRIEF-REVIEWER");
    assert!(
        runs.iter().any(|run| run.role.is_none()),
        "the lifetime owning run is recorded on the ticket itself"
    );
    // Both tabs land in the ticket's ONE workspace.
    assert_eq!(herdr.opened.len(), 2);
    assert!(
        herdr.opened_in.iter().all(|workspace| *workspace == herdr.opened_in[0]),
        "the lifetime + BRIEF tabs share the ticket workspace: {:?}",
        herdr.opened_in
    );
}

/// Task 2.3 + 3.2 — the create-spec trigger swaps the BRIEF-REVIEWER out
/// (session archived), spawns the SPEC roster in the ticket's ONE workspace
/// (the SAME ticket — the stage advanced in place), and delivers the
/// SPEC prompt to the LIFETIME session (not a fresh one).
#[laravel::test]
async fn spec_trigger_swaps_the_brief_reviewer_for_the_spec_roster(_app: Application) {
    let ticket_ref = stage_ticket(Stage::Brief, "spec swap").await; // KB-1
    let service = LiveSpawnService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    // Brief creation first: the lifetime agent + BRIEF-REVIEWER (the roster the
    // spec trigger must swap out).
    service
        .spawn_at_brief_with(&mut driver, &mut herdr, &ticket_ref, Actor::Auto)
        .await
        .unwrap();
    let brief_reviewer_session = "ses_2".to_string();

    // The ticket's stage advances in place (what the create-spec trigger does
    // before this core fires).
    TicketRepository.set_stage(&ticket_ref, Stage::Spec).await.unwrap();

    // The create-spec trigger.
    service
        .spawn_roster_at_trigger_with(
            &mut driver,
            &mut herdr,
            &ticket_ref,
            RosterKey::Spec,
            Stage::Spec,
            Actor::Auto,
        )
        .await
        .unwrap();

    // The BRIEF-REVIEWER's session is archived (swapped out at the trigger).
    assert!(
        driver.archived.contains(&brief_reviewer_session),
        "the BRIEF-REVIEWER session archives: {:?}",
        driver.archived
    );
    // The SPEC roster: writer + reviewer, parented by the LIFETIME session
    // (ses_1), landing in the ticket's ONE workspace.
    let spec_spawns: Vec<_> = driver
        .spawned
        .iter()
        .filter(|(_, title, _)| title.starts_with("KB-1 Spec SPEC-"))
        .collect();
    assert_eq!(spec_spawns.len(), 2, "SPEC-WRITER + SPEC-REVIEWER");
    assert!(
        spec_spawns.iter().all(|(parent, _, _)| parent == "ses_1"),
        "the SPEC roster is parented by the lifetime session"
    );
    // The SPEC prompt reaches the LIFETIME session (ses_1), behind the header.
    assert_eq!(driver.prompted.len(), 1, "exactly one prompt — to the lifetime agent");
    let (prompted_session, prompt) = &driver.prompted[0];
    assert_eq!(
        prompted_session, "ses_1",
        "the prompt goes to the LIFETIME session, not a freshly created one"
    );
    let spec_prompt = stage_prompts::stock_prompt(Stage::Spec).replace("{ticket_ref}", &ticket_ref);
    assert!(
        prompt.ends_with(&spec_prompt),
        "the SPEC stage prompt follows the header — {{ticket_ref}} substituted at delivery"
    );
    // Task 4.4 routing — the spec authoring work is briefed to the
    // SPEC-WRITER specialist (the prompt's routing cell), not performed by
    // the lifetime agent.
    assert!(
        prompt.contains("SPEC-WRITER"),
        "the spec authoring work is briefed to the SPEC-WRITER specialist (task 4.4): {prompt}"
    );
    assert!(
        prompt.contains("Brief the spec writer"),
        "the prompt's routing passes the spec work to the spec writer (task 4.4): {prompt}"
    );
    // ONE workspace for the ticket: every tab — the lifetime agent's, the
    // archived BRIEF-REVIEWER's, and the SPEC roster's — lands inside it.
    assert_eq!(herdr.workspaces.len(), 1, "the ticket's ONE workspace");
    assert!(
        herdr.opened_in.iter().all(|workspace| *workspace == herdr.opened_in[0]),
        "every tab lands in the ticket's workspace: {:?}",
        herdr.opened_in
    );
}

/// Task 3.1 — the create-tasks trigger spawns the tasks-AUTHORING roster
/// (TASK-BUILDER / TASK-REVIEWER — `RosterKey::Tasks`, distinct from the Go
/// trigger's `ExecuteTasks` pair) in the ticket's ONE workspace, and delivers
/// the TASKS prompt to the lifetime agent (lazily ensured on the
/// ticket itself).
#[laravel::test]
async fn tasks_trigger_spawns_the_authoring_roster_and_prompts_the_lifetime_agent(_app: Application) {
    let ticket_ref = stage_ticket(Stage::Spec, "tasks authoring").await; // KB-1
    // The ticket's stage advances in place (what the create-tasks trigger does
    // before this core fires).
    TicketRepository.set_stage(&ticket_ref, Stage::Tasks).await.unwrap();
    let service = LiveSpawnService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    service
        .spawn_roster_at_trigger_with(
            &mut driver,
            &mut herdr,
            &ticket_ref,
            RosterKey::Tasks,
            Stage::Tasks,
            Actor::Auto,
        )
        .await
        .unwrap();

    // The lifetime agent is lazily ensured on the ticket itself.
    assert_eq!(
        driver.renamed,
        [("ses_1".to_string(), "KB-1 Kanbyte".to_string())],
        "the lifetime agent is minted on the ticket itself"
    );
    // The TASKS authoring roster: builder + reviewer on the ticket.
    let tasks_spawns: Vec<_> = driver
        .spawned
        .iter()
        .filter(|(_, title, _)| title.starts_with("KB-1 Tasks TASK-"))
        .collect();
    assert_eq!(tasks_spawns.len(), 2, "TASK-BUILDER + TASK-REVIEWER");
    assert!(tasks_spawns[0].1.contains("TASK-BUILDER"), "{}", tasks_spawns[0].1);
    assert!(tasks_spawns[1].1.contains("TASK-REVIEWER"), "{}", tasks_spawns[1].1);
    // The TASKS prompt reaches the lifetime session.
    assert_eq!(driver.prompted.len(), 1);
    assert_eq!(driver.prompted[0].0, "ses_1");
    let tasks_prompt = stage_prompts::stock_prompt(Stage::Tasks).replace("{ticket_ref}", &ticket_ref);
    assert!(
        driver.prompted[0].1.ends_with(&tasks_prompt),
        "the TASKS stage prompt follows the header — {{ticket_ref}} substituted at delivery"
    );
    // Task 4.4 routing — the task-AUTHORING work is briefed to the
    // TASK-BUILDER specialist (the authoring pair's author), distinct from
    // the execute brief Go delivers.
    assert!(
        driver.prompted[0].1.contains("TASK-BUILDER"),
        "the authoring work is briefed to the TASK-BUILDER specialist (task 4.4): {}",
        driver.prompted[0].1
    );
}

/// Task 2.3 + task 4.4 routing — the green-light trigger delivers the
/// BRIEF prompt to the LIFETIME session and spawns NO roster (the
/// BRIEF roster already landed at brief creation). The 4.4 routing point:
/// the opening-Brief authoring work is briefed to the lifetime agent itself
/// (it authors the Brief; BRIEF-REVIEWER reviews it) — never passed to a
/// sub-agent.
#[laravel::test]
async fn green_light_prompts_the_lifetime_agent_without_a_roster(_app: Application) {
    let brief_ref = stage_ticket(Stage::Brief, "green work").await; // KB-1
    let service = LiveSpawnService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    // Brief creation first (the lifetime agent + BRIEF roster), then focus the
    // recorder on the green-light trigger.
    service
        .spawn_at_brief_with(&mut driver, &mut herdr, &brief_ref, Actor::Auto)
        .await
        .unwrap();
    driver.prompted.clear();
    driver.spawned.clear();

    service
        .prompt_after_green_light_with(&mut driver, &mut herdr, &brief_ref, Actor::Auto)
        .await
        .unwrap();

    // The BRIEF prompt is delivered to the lifetime session.
    assert_eq!(driver.prompted.len(), 1, "the BRIEF prompt is delivered");
    assert_eq!(driver.prompted[0].0, "ses_1", "to the lifetime session");
    let brief_prompt = stage_prompts::stock_prompt(Stage::Brief).replace("{ticket_ref}", &brief_ref);
    assert!(
        driver.prompted[0].1.ends_with(&brief_prompt),
        "the BRIEF stage prompt follows the header — {{ticket_ref}} substituted at delivery"
    );
    // Task 4.4 routing — the prompt IS the opening-Brief authoring work, and
    // it went to the LIFETIME agent (which authors the Brief; BRIEF-REVIEWER
    // reviews it), not to a sub-agent.
    assert!(
        driver.prompted[0].1.contains("Populate the ticket's UI fields"),
        "the BRIEF prompt is the Brief authoring work briefed to the lifetime agent (task 4.4): {}",
        driver.prompted[0].1
    );
    // NO roster spawns at green light.
    assert!(driver.spawned.is_empty(), "green light spawns no roster");
}

/// Task 2.2 — the Go retarget's lazy-ensure path: a ticket with NO lifetime run
/// (pre-change / gate-off history) gets one ensured on ITSELF when Go fires,
/// and the stage roster + prompt ride that lifetime agent (no fresh per-stage
/// owning session).
#[laravel::test]
async fn go_lazily_ensures_the_lifetime_agent_on_a_ticket_without_one(_app: Application) {
    let tasks_ref = tasks_ticket("lazy ensure").await; // KB-1
    let service = LiveSpawnService::new();
    let mut driver = RecordingDriver::default();
    let mut herdr = RecordingHerdr::default();

    // Go on the Tasks ticket: no lifetime run exists yet → lazily ensure on
    // the ticket itself.
    service
        .spawn_for_stage_with(&mut driver, &mut herdr, &tasks_ref, Actor::Auto)
        .await
        .unwrap();

    // The lifetime agent is minted on the ticket itself.
    assert_eq!(
        driver.renamed,
        [("ses_1".to_string(), "KB-1 Kanbyte".to_string())],
        "the lifetime agent is ensured on the ticket itself"
    );
    let ticket_runs = AgentRunRepository.for_ticket(&tasks_ref).await.unwrap();
    assert!(
        ticket_runs.iter().any(|run| run.role.is_none()),
        "the owning run lands on the ticket"
    );
    // The ExecuteTasks roster spawns on the ticket.
    let exec_spawns: Vec<_> = driver
        .spawned
        .iter()
        .filter(|(_, title, _)| title.starts_with("KB-1 Tasks TASK-EXECUTOR"))
        .collect();
    assert_eq!(exec_spawns.len(), 2, "the TASK-EXECUTOR pair");
    // The stage prompt reaches the lifetime session.
    assert_eq!(driver.prompted[0].0, "ses_1", "the prompt goes to the lifetime agent");
}

// --- add-agent-registry task 4.3: the Go-time pin chain (D3) ----------------
//
// The chain (refine-settings-prompts-and-stage-models F2-A extends it at the
// front): the STAGE's selected model (the F1-A frontmatter `model:` key —
// when set, the owner's absolute precedence) → the ticket's assigned agent's
// pin → `agent.default_assigned`'s pin → the global `opencode_model` setting
// → the server default. Hermetic by construction — `resolve_model_pin` reads
// the stores and returns the pin; no driver, no spawn, no OpenCode server is
// ever touched (owner guardrail: no live agents from test activity).

fn registry_entry(name: &str, model: Option<&str>) -> AgentRegistryEntry {
    AgentRegistryEntry {
        name: name.to_string(),
        role: "the test agent".to_string(),
        model: model.map(str::to_string),
        icon: None,
        enabled: true,
    }
}

/// The tier-4 app: the global model pin unset (an empty scratch kanbyte.env
/// — no `opencode_model` entry reads as unset), so an unconfigured ticket
/// resolves to NO pin at all: the server default.
fn app_no_global_model() -> Application {
    app::testing::configure().create()
}

/// Tier 4 — nothing configured anywhere: no pin, the server default applies.
#[laravel::test(app = app_no_global_model)]
async fn the_pin_chain_falls_through_to_the_server_default(_app: Application) {
    let reference = tasks_ticket("unconfigured pin").await;
    assert_eq!(
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Tasks))
            .await
            .unwrap(),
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
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Tasks))
            .await
            .unwrap(),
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
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Tasks))
            .await
            .unwrap(),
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
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Tasks))
            .await
            .unwrap(),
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
        LiveSpawnService::new()
            .resolve_model_pin(&pinless, Some(Stage::Tasks))
            .await
            .unwrap(),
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
        LiveSpawnService::new()
            .resolve_model_pin(&ghost, Some(Stage::Tasks))
            .await
            .unwrap(),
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
        LiveSpawnService::new()
            .resolve_model_pin(&never, Some(Stage::Tasks))
            .await
            .unwrap(),
        Some("provider/default-model".to_string())
    );
}

// --- refine-settings-prompts-and-stage-models task 4.3: the F2-A stage-model
// tier (the chain's new top tier) ------------------------------------------------------------

/// The F1-A fixture: a scratch project dir carrying ONE stage prompt file
/// (the given content — frontmatter when the test pins a stage model), with
/// `project_dir` pointed at it. The tag keeps the dir unique per test (the
/// suite runs in parallel).
fn app_with_stage_prompt(tag: &str, stage: Stage, file_content: &str) -> Application {
    let dir = std::env::temp_dir().join(format!("kanbyte-live-spawn-stage-model-{tag}-{}", std::process::id()));
    let path = stage_prompts::project_prompt_path(dir.to_string_lossy().as_ref(), stage);
    std::fs::create_dir_all(path.parent().expect("the prompt path has a parent")).unwrap();
    std::fs::write(&path, file_content).unwrap();
    app::testing::configure_with_conf(&format!(
        "live_spawn = false\nopencode_api_url = http://127.0.0.1:1\nproject_dir = {}\n",
        dir.display()
    ))
    .create()
}

/// F2-A — the selected stage model is the TOP tier: when the stage's prompt
/// file carries a `model:` frontmatter key, it WINS over the assigned agent's
/// pin (the owner's absolute precedence) and every tier below.
#[laravel::test(app = app_stage_model_override)]
async fn the_selected_stage_model_overrides_the_assigned_agents_pin(_app: Application) {
    SqliteAgentRepository
        .create(&registry_entry("ada", Some("provider/assigned-model")))
        .await
        .unwrap();
    SettingsService::new()
        .set(SettingKey::OpencodeModel, "global/model", Actor::HumanUi)
        .await
        .unwrap();
    let reference = tasks_ticket("stage model override").await;
    TicketRepository
        .set_assigned_agent(&reference, Some("ada".to_string()))
        .await
        .unwrap();

    assert_eq!(
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Tasks))
            .await
            .unwrap(),
        Some("provider/stage-model".to_string()),
        "the stage's selected model is the top tier — it overrides the assigned agent's pin"
    );
}

fn app_stage_model_override() -> Application {
    app_with_stage_prompt(
        "override",
        Stage::Tasks,
        "---\nmodel: provider/stage-model\n---\n\nthe tasks prompt",
    )
}

/// F2-A — unset stage model (no frontmatter on the stage's prompt file): the
/// existing chain is UNCHANGED — the assigned agent's pin still fronts. And a
/// `None` stage (the ticket's stage unknown — a missing ticket) skips the
/// stage tier entirely.
#[laravel::test(app = app_stage_model_unset)]
async fn an_unset_stage_model_falls_through_to_the_existing_chain(_app: Application) {
    SqliteAgentRepository
        .create(&registry_entry("ada", Some("provider/assigned-model")))
        .await
        .unwrap();
    let reference = tasks_ticket("stage model unset").await;
    TicketRepository
        .set_assigned_agent(&reference, Some("ada".to_string()))
        .await
        .unwrap();

    assert_eq!(
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Tasks))
            .await
            .unwrap(),
        Some("provider/assigned-model".to_string()),
        "no frontmatter ⇒ the stage tier falls through to the assigned agent's pin"
    );
    assert_eq!(
        LiveSpawnService::new()
            .resolve_model_pin(&reference, None)
            .await
            .unwrap(),
        Some("provider/assigned-model".to_string()),
        "a None stage skips the stage tier — the chain is exactly the pre-change one"
    );
}

fn app_stage_model_unset() -> Application {
    app_with_stage_prompt("unset", Stage::Tasks, "the tasks prompt, no frontmatter")
}

/// F2-A — the Done-close archival resolves the chain against the DONE stage:
/// the done.md frontmatter model tops the archival adapter's pin (the spec's
/// precedence scenario — "the Done-close archival uses the Done stage's
/// model"). The archival entry passes `Some(Stage::Done)` through this same
/// chain (the inline resolution is the implementation detail this pins).
#[laravel::test(app = app_stage_model_done_tier)]
async fn the_done_stage_model_tops_the_archival_pin_chain(_app: Application) {
    SqliteAgentRepository
        .create(&registry_entry("ada", Some("provider/assigned-model")))
        .await
        .unwrap();
    SettingsService::new()
        .set(SettingKey::OpencodeModel, "global/model", Actor::HumanUi)
        .await
        .unwrap();
    let reference = tasks_ticket("done stage model").await;
    TicketRepository
        .set_assigned_agent(&reference, Some("ada".to_string()))
        .await
        .unwrap();

    assert_eq!(
        LiveSpawnService::new()
            .resolve_model_pin(&reference, Some(Stage::Done))
            .await
            .unwrap(),
        Some("provider/done-model".to_string()),
        "the Done stage's selected model tops the chain the Done-close archival resolves through"
    );
}

fn app_stage_model_done_tier() -> Application {
    app_with_stage_prompt(
        "done-tier",
        Stage::Done,
        "---\nmodel: provider/done-model\n---\n\nthe done prompt",
    )
}
