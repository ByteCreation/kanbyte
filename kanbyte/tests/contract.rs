//! Phase E-2 contract pilots (task 5.4; api-parity R2): the two mandated
//! dual-path scenarios — the stage trigger and the todo pause — each driven
//! via BOTH channels (no-token HumanUi vs scoped-token agent) through the
//! harness in `tests/contract/parity.rs`, asserting identical resulting state
//! + identical event-log shape with ONLY the actor differing.
//!
//! Add-settings-page (task 7.1) stacks the settings pilot on the same
//! harness: the theme set/clear via both channels — ticketless
//! `config_changed` events split by actor, identical GET snapshots.
//!
//! Add-agent-registry (task 7.1) stacks two more pilots: the assign-agent
//! write via both channels (ticket-level `agent_assigned` frames + the
//! extended ticket snapshot carrying `assigned_agent`), and the registry
//! CRUD path (ticketless `agent_registry_changed` events split by actor,
//! the settings pilot's pattern).
//!
//! Add-session-recovery (task 6.1) stacks the two recovery pilots on the
//! same harness — reconnect and restart via both channels. Hermetic: the
//! OpenCode endpoint is the rule-based shim (`session_recovery/support.rs`
//! — the developer's server is NEVER touched), `HERDR_BIN` is a dead path
//! (the adapter degrades; the DB tab records still attach — what the
//! assertions read). The harness's run-id normalization (a JSON detail's
//! `run_id` → `<RUN>`) carries the per-chain run ordinals the same way it
//! carries references.
//!
//! These pilots formalize the comparison the ad-hoc parity tests in the api_*
//! suites carried by hand (those stay green, untouched — additive): the
//! harness now owns the normalization rules, and the pilots assert FULL-chain
//! event parity + normalized state snapshots rather than spot checks.
//!
//! Pre-state fixtures: todos hang off artifacts, and the pilots seed
//! artifact+todo rows repository-level (the established test pattern — see
//! tests/api_pipeline_outcomes.rs) to establish their pre-state; the
//! agent-driven creation endpoint (`POST /api/tickets/{reference}/todos`,
//! add-todo-creation) is exercised in tests/api_todo_creation.rs instead.
//! Every ACTION under test goes through the API on both channels.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

// The harness lives in `tests/contract/parity.rs` (the contract-harness
// module); `tests/contract.rs` is the crate root, so the module needs an
// explicit path (a plain `mod parity;` would resolve to `tests/parity.rs`).
#[path = "contract/parity.rs"]
mod parity;

// The session-recovery legs share the hermetic OpenCode shim + app fixture
// with tests/api_session_recovery.rs (add-session-recovery task 6.1).
#[path = "session_recovery/support.rs"]
mod support;

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — the ticket-creating pilots seed it.
#[path = "essential_config/support.rs"]
mod essential_config;

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::agent_registry::{AgentRegistryService, NewAgent};
use app::application::event_log::EventLogService;
use app::domain::{Actor, RunStatus, Stage, owning_session_name};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::todos::TodoRepository;

use support::app_recovery;

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-contract-agent-000000000000000000000";

/// The recovery pilots' agent-channel token (fake placeholder — reviewer N2).
const RECOVERY_TOKEN: &str = "fake-test-token-contract-recovery-00000000000000";

/// The api-parity R2 scenario 1 — the stage trigger (create-spec) via both
/// paths on equivalent state: identical resulting state + identical
/// event-log shape, only the actor differing. Single-ticket lifecycle: the
/// trigger moves the ONE ticket to Spec IN PLACE — no successor, no closed
/// predecessor.
#[laravel::test]
async fn the_stage_trigger_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    essential_config::seed().await;
    parity::scoped_token(
        "contract-agent",
        AGENT_TOKEN,
        &["tickets:write", "pipeline:trigger", "actor:kanbyte-agent"],
    )
    .await;

    // Side A — the UI path (no bearer token ⇒ HumanUi, gap G5).
    app.post("/api/tickets")
        .json(json!({
            "title": "parity stage trigger",
            "description": "the dual-path contract pilot",
            "tags": ["parity"],
        }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();

    // Side B — the agent API path (scoped token ⇒ Kanbyte agent) on
    // equivalent state: identical input, references shifted by one.
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({
            "title": "parity stage trigger",
            "description": "the dual-path contract pilot",
            "tags": ["parity"],
        }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-2/green-light")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();

    // THE STAGE TRIGGER via both channels — the ticket advances in place.
    app.post("/api/tickets/KB-1/create-spec")
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "spec", "status": "pending" } }));
    // Idempotency (AGENT_API conventions): a retry never duplicates the transition.
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();

    app.post("/api/tickets/KB-2/create-spec")
        .token(AGENT_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-2", "stage": "spec", "status": "pending" } }));
    app.post("/api/tickets/KB-2/create-spec")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();

    // Identical resulting state: the two tickets' snapshots match modulo the
    // minted references (normalized by the harness).
    let ui_chain = vec!["KB-1".to_string()];
    let agent_chain = vec!["KB-2".to_string()];
    assert_eq!(
        parity::ticket_snapshots(&ui_chain).await,
        parity::ticket_snapshots(&agent_chain).await,
        "the stage trigger produced different state on the two paths"
    );

    // Identical event-log shape, only the actor differing (api-parity R2):
    // the ticket's sequence, with the expected kind shape pinned.
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events = parity::chain_events(&all, &ui_chain);
    let agent_events = parity::chain_events(&all, &agent_chain);
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "KanByte agent");

    let ui_frames = parity::frames(&ui_events);
    let kinds: Vec<&str> = ui_frames.iter().map(|frame| frame.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["ticket_created", "human_green_light", "stage_triggered"],
        "the stage trigger's event shape drifted from the pinned contract"
    );
}

/// The api-parity R2 scenario 2 — todo pause via both paths on equivalent
/// state: identical resulting state + identical event-log shape, only the
/// actor differing. The board-ui R6 scenario (pause → resume) completes on
/// both channels.
#[laravel::test]
async fn the_todo_pause_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    essential_config::seed().await;
    parity::scoped_token(
        "contract-agent",
        AGENT_TOKEN,
        &[
            "tickets:write",
            "pipeline:trigger",
            "todos:write",
            "actor:kanbyte-agent",
        ],
    )
    .await;

    // Side A — the UI path (no token ⇒ HumanUi): KB-1 Brief → green-light →
    // Spec → Tasks, all IN PLACE on the one ticket, execution started (go).
    app.post("/api/tickets")
        .json(json!({ "title": "parity todo pause", "description": "the dual-path contract pilot" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();
    app.post("/api/tickets/KB-1/go").await.assert_ok();

    // Side B — the agent API path (scoped token ⇒ Kanbyte agent): KB-2,
    // identical input on equivalent state.
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({ "title": "parity todo pause", "description": "the dual-path contract pilot" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-2/green-light")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/create-spec")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/create-tasks")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/go").token(AGENT_TOKEN).await.assert_ok();

    // Pre-state fixtures: an artifact + two todos on each side's Tasks-stage
    // artifact (the never-reused todo ids mint globally: side A gets
    // todo-1/todo-2, side B todo-3/todo-4).
    let ui_artifact = ArtifactRepository.create("KB-1", Stage::Tasks).await.unwrap();
    TodoRepository.create(ui_artifact.db_id).await.unwrap();
    TodoRepository.create(ui_artifact.db_id).await.unwrap();
    let agent_artifact = ArtifactRepository.create("KB-2", Stage::Tasks).await.unwrap();
    TodoRepository.create(agent_artifact.db_id).await.unwrap();
    TodoRepository.create(agent_artifact.db_id).await.unwrap();

    // Each todo is in-progress on its own path (the popup lives on
    // in-progress rows — board-ui R6).
    app.patch("/api/todos/todo-1/status")
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();
    app.patch("/api/todos/todo-3/status")
        .token(AGENT_TOKEN)
        .json(json!({ "status": "in-progress" }))
        .await
        .assert_ok();

    // THE TODO PAUSE via both channels.
    app.post("/api/todos/todo-1/pause")
        .await
        .assert_ok()
        .assert_json(json!({ "todo": { "id": "todo-1", "status": "paused" } }));
    app.post("/api/todos/todo-3/pause")
        .token(AGENT_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "todo": { "id": "todo-3", "status": "paused" } }));

    // Identical resulting state: the paused todos and the whole tickets'
    // snapshots match modulo references (normalized).
    let ui_chain: Vec<String> = ["KB-1"].iter().map(|s| (*s).to_string()).collect();
    let agent_chain: Vec<String> = ["KB-2"].iter().map(|s| (*s).to_string()).collect();
    assert_eq!(
        parity::todo_snapshots(&["todo-1".to_string()]).await,
        parity::todo_snapshots(&["todo-3".to_string()]).await,
        "the pause produced different todo state on the two paths"
    );
    assert_eq!(
        parity::ticket_snapshots(&ui_chain).await,
        parity::ticket_snapshots(&agent_chain).await,
        "the pause pilot's tickets diverged in state"
    );

    // Identical event-log shape, only the actor differing (api-parity R2):
    // the ticket's sequence (creation → gate → spec → tasks → go →
    // in-progress → paused), with the pause event pinned.
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events = parity::chain_events(&all, &ui_chain);
    let agent_events = parity::chain_events(&all, &agent_chain);
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "KanByte agent");
    assert!(
        parity::frames(&ui_events).iter().any(|frame| frame.kind == "paused"),
        "the pause event is missing from the chain's log"
    );

    // The board-ui R6 scenario completes with resume on both channels —
    // parity holds after it too (one more event per chain).
    app.post("/api/todos/todo-1/resume").await.assert_ok();
    app.post("/api/todos/todo-3/resume")
        .token(AGENT_TOKEN)
        .await
        .assert_ok();
    let all = EventLogService::new().all_events().await.unwrap();
    parity::assert_dual_path_parity(
        &parity::chain_events(&all, &ui_chain),
        "human-UI",
        &parity::chain_events(&all, &agent_chain),
        "KanByte agent",
    );
    assert_eq!(
        parity::todo_snapshots(&["todo-1".to_string()]).await,
        parity::todo_snapshots(&["todo-3".to_string()]).await,
        "the resume produced different todo state on the two paths"
    );
}

/// The adjudicated E2-FLAG-1 follow-up — the update-prompt channel (the
/// board-ui R3 Update control's dedicated endpoint) via both paths on
/// equivalent state: identical resulting state + identical event-log shape,
/// only the actor differing. The guard family lives in
/// `tests/api_update_prompt.rs`; this pilot carries the contract-harness
/// rules for the new endpoint.
#[laravel::test]
async fn the_update_prompt_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    essential_config::seed().await;
    parity::scoped_token("contract-agent", AGENT_TOKEN, &["tickets:write", "actor:kanbyte-agent"]).await;

    // Equivalent state: one ticket per path.
    app.post("/api/tickets")
        .json(json!({ "title": "parity update prompt", "description": "the dual-path contract pilot" }))
        .await
        .assert_created();
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({ "title": "parity update prompt", "description": "the dual-path contract pilot" }))
        .await
        .assert_created();

    // THE UPDATE PROMPT via both channels — identical input.
    app.post("/api/tickets/KB-1/update-prompt")
        .json(json!({ "message": "wrap the migration in a transaction" }))
        .await
        .assert_ok();
    app.post("/api/tickets/KB-2/update-prompt")
        .token(AGENT_TOKEN)
        .json(json!({ "message": "wrap the migration in a transaction" }))
        .await
        .assert_ok();

    // Identical resulting state: the channel is event-only (the ticket
    // contents are unchanged on both sides)...
    let ui_chain = vec!["KB-1".to_string()];
    let agent_chain = vec!["KB-2".to_string()];
    assert_eq!(
        parity::ticket_snapshots(&ui_chain).await,
        parity::ticket_snapshots(&agent_chain).await,
        "the update prompt produced different state on the two paths"
    );

    // ...and identical event-log shape, only the actor differing — with the
    // update-specific detail pinned.
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events = parity::chain_events(&all, &ui_chain);
    let agent_events = parity::chain_events(&all, &agent_chain);
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "KanByte agent");

    let ui_frames = parity::frames(&ui_events);
    let kinds: Vec<&str> = ui_frames.iter().map(|frame| frame.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["ticket_created", "message_injected"],
        "the update prompt's event shape drifted from the pinned contract"
    );
    assert!(
        ui_frames
            .iter()
            .any(|frame| frame.detail == "update prompt to the executing agent: wrap the migration in a transaction"),
        "the update-specific event detail is missing from the pilot chain"
    );
}

/// The add-settings-page dual-path pilot (task 7.1) — the settings write
/// (theme set + clear) via both paths: identical resulting state (GET
/// snapshot) + identical `config_changed` frame sequences, only the actor
/// differing (api-parity R2).
///
/// Settings events are TICKETLESS (system-scoped), so `chain_events` (which filters by
/// ticket reference) does not apply: both sides run the SAME self-contained
/// sequence (PUT theme=dark → DELETE theme) on the shared store, and the
/// sides are split by their recorded actor — the harness's frame rules
/// (kind + stage + normalized detail; the actor checked separately) still
/// own the comparison. The Playwright UI leg (e2e/settings.spec.ts) mirrors
/// these rules against the same endpoints.
#[laravel::test]
async fn the_settings_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    parity::scoped_token(
        "contract-agent",
        AGENT_TOKEN,
        &["settings:read", "settings:write", "actor:overseer-agent"],
    )
    .await;

    // The baseline snapshot: every item resolved from the default tier (a
    // fresh scratch kanbyte.env — no file entries).
    let baseline = app.get("/api/settings").await.assert_ok().json();

    // Side A — the UI path (no bearer token ⇒ HumanUi, gap G5): the same
    // self-contained sequence the settings page's controls drive.
    app.put("/api/settings/theme")
        .json(json!({ "value": "dark" }))
        .await
        .assert_ok()
        .assert_json(json!({ "setting": { "key": "theme", "value": "dark", "source": "file" } }));
    app.delete("/api/settings/theme").await.assert_ok();

    let after_ui = app.get("/api/settings").await.assert_ok().json();
    assert_eq!(after_ui, baseline, "the UI path left different settings state");

    // Side B — the agent API path (scoped token ⇒ Overseer-Agent): the
    // identical sequence on the shared store.
    app.put("/api/settings/theme")
        .token(AGENT_TOKEN)
        .json(json!({ "value": "dark" }))
        .await
        .assert_ok()
        .assert_json(json!({ "setting": { "key": "theme", "value": "dark", "source": "file" } }));
    app.delete("/api/settings/theme").token(AGENT_TOKEN).await.assert_ok();

    let after_agent = app.get("/api/settings").await.assert_ok().json();
    assert_eq!(after_agent, baseline, "the agent path left different settings state");
    assert_eq!(after_agent, after_ui, "the two paths converged on different state");

    // Identical event-log shape, only the actor differing (api-parity R2):
    // the ticketless config_changed events, split by their recorded actor.
    let all = EventLogService::new().all_events().await.unwrap();
    let changes: Vec<_> = all
        .iter()
        .filter(|event| event.kind == "config_changed")
        .cloned()
        .collect();
    let ui_events: Vec<_> = changes
        .iter()
        .filter(|event| event.actor == "human-UI")
        .cloned()
        .collect();
    let agent_events: Vec<_> = changes
        .iter()
        .filter(|event| event.actor == "Overseer-Agent")
        .cloned()
        .collect();
    assert_eq!(changes.len(), 4, "two audited changes per path, none missing");
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "Overseer-Agent");

    // The pinned D9 frame shape: set (default → file) then clear (file →
    // default — theme has no default value, D3).
    let ui_frames = parity::frames(&ui_events);
    let kinds: Vec<&str> = ui_frames.iter().map(|frame| frame.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["config_changed", "config_changed"],
        "the settings pilot's event shape drifted from the pinned contract"
    );
    let set_detail: serde_json::Value = serde_json::from_str(&ui_frames[0].detail).expect("the detail is JSON");
    assert_eq!(
        set_detail,
        json!({
            "key": "theme",
            "old_value": null,
            "new_value": "dark",
            "old_source": "default",
            "new_source": "file",
        }),
        "the set's audit detail drifted from the D9 wire shape"
    );
    let clear_detail: serde_json::Value = serde_json::from_str(&ui_frames[1].detail).expect("the detail is JSON");
    assert_eq!(
        clear_detail,
        json!({
            "key": "theme",
            "old_value": "dark",
            "new_value": null,
            "old_source": "file",
            "new_source": "default",
        }),
        "the clear's audit detail drifted from the D9 wire shape"
    );
}

/// The add-agent-registry dual-path pilot (task 7.1) — the assign-agent
/// write via both paths on equivalent state: identical resulting state (the
/// ticket snapshots now carry `assigned_agent`) + identical `agent_assigned`
/// frames, only the actor differing (api-parity R2). The guard family lives
/// in `tests/api_agents.rs`; this pilot carries the contract-harness rules
/// for the new endpoint.
#[laravel::test]
async fn the_assign_agent_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    essential_config::seed().await;
    parity::scoped_token("contract-agent", AGENT_TOKEN, &["tickets:write", "actor:kanbyte-agent"]).await;

    // The registry fixture: one enabled agent, seeded once through the
    // service (shared state — the assignment target of both paths; the seed's
    // ticketless audit event belongs to no chain).
    AgentRegistryService::new()
        .create(
            NewAgent {
                name: "ada".to_string(),
                role: "the builder".to_string(),
                model: None,
                icon: None,
                enabled: Some(true),
            },
            Actor::HumanUi,
        )
        .await
        .expect("the registry fixture is created");

    // Chain A — the UI path (no bearer token ⇒ HumanUi, gap G5).
    app.post("/api/tickets")
        .json(json!({ "title": "parity assign", "description": "the dual-path contract pilot" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/assign-agent")
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "assigned_agent": "ada" } }));

    // Chain B — the agent API path (scoped token ⇒ Kanbyte agent) on
    // equivalent state.
    app.post("/api/tickets")
        .token(AGENT_TOKEN)
        .json(json!({ "title": "parity assign", "description": "the dual-path contract pilot" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-2/assign-agent")
        .token(AGENT_TOKEN)
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-2", "assigned_agent": "ada" } }));

    // Identical resulting state: the assignments match (the snapshot carries
    // `assigned_agent` — assignment IS ticket state).
    let ui_chain = vec!["KB-1".to_string()];
    let agent_chain = vec!["KB-2".to_string()];
    assert_eq!(
        parity::ticket_snapshots(&ui_chain).await,
        parity::ticket_snapshots(&agent_chain).await,
        "the assignment produced different state on the two paths"
    );

    // Identical event-log shape, only the actor differing (api-parity R2):
    // creation + the assignment, with the D3 frame shape pinned.
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events = parity::chain_events(&all, &ui_chain);
    let agent_events = parity::chain_events(&all, &agent_chain);
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "KanByte agent");

    let ui_frames = parity::frames(&ui_events);
    let kinds: Vec<&str> = ui_frames.iter().map(|frame| frame.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["ticket_created", "agent_assigned"],
        "the assignment's event shape drifted from the pinned contract"
    );
    let detail: serde_json::Value = serde_json::from_str(&ui_frames[1].detail).expect("the detail is JSON");
    assert_eq!(
        detail,
        json!({ "agent": "ada", "previous": null }),
        "the assignment's audit detail drifted from the D3 wire shape"
    );
}

/// The registry CRUD sequence both pilot sides run: create → merge-update →
/// remove (identical inputs, so the audited frames are identical). The token
/// selects the channel: None ⇒ the UI path (no bearer ⇒ HumanUi), Some ⇒ the
/// agent API path.
async fn run_registry_sequence(app: &Application, token: Option<&str>) {
    let mut request = app.post("/api/agents");
    if let Some(token) = token {
        request = request.token(token);
    }
    request
        .json(json!({ "name": "ada", "role": "the builder" }))
        .await
        .assert_status(201);

    let mut request = app.patch("/api/agents/ada");
    if let Some(token) = token {
        request = request.token(token);
    }
    request.json(json!({ "role": "the reviewer" })).await.assert_ok();

    let mut request = app.delete("/api/agents/ada");
    if let Some(token) = token {
        request = request.token(token);
    }
    request.await.assert_ok();
}

/// The add-agent-registry dual-path pilot (task 7.1) — the registry CRUD
/// path via both channels: identical resulting state (the listing snapshot
/// returns to the empty baseline) + identical ticketless
/// `agent_registry_changed` frame sequences, only the actor differing
/// (api-parity R2). The settings pilot's pattern: registry events are
/// TICKETLESS (the registry is configuration, like `config_changed`), so
/// `chain_events` does not apply — both sides run the SAME self-contained
/// sequence (create → update → remove) on the shared registry, and the sides
/// are split by their recorded actor.
#[laravel::test]
async fn the_registry_crud_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    parity::scoped_token(
        "contract-agent",
        AGENT_TOKEN,
        &["agents:read", "agents:write", "actor:overseer-agent"],
    )
    .await;

    // The baseline snapshot: a fresh database starts empty (portability —
    // design decision 13).
    let baseline = app.get("/api/agents").await.assert_ok().json();
    assert_eq!(baseline["agents"].as_array().unwrap().len(), 0);

    // Side A — the UI path (no bearer token ⇒ HumanUi, gap G5).
    run_registry_sequence(&app, None).await;
    let after_ui = app.get("/api/agents").await.assert_ok().json();
    assert_eq!(after_ui, baseline, "the UI path left different registry state");

    // Side B — the agent API path (scoped token ⇒ Overseer-Agent).
    run_registry_sequence(&app, Some(AGENT_TOKEN)).await;
    let after_agent = app.get("/api/agents").await.assert_ok().json();
    assert_eq!(after_agent, baseline, "the agent path left different registry state");
    assert_eq!(after_agent, after_ui, "the two paths converged on different state");

    // Identical event-log shape, only the actor differing (api-parity R2):
    // the ticketless agent_registry_changed events, split by their recorded
    // actor — three audited changes per path.
    let all = EventLogService::new().all_events().await.unwrap();
    let changes: Vec<_> = all
        .iter()
        .filter(|event| event.kind == "agent_registry_changed")
        .cloned()
        .collect();
    let ui_events: Vec<_> = changes
        .iter()
        .filter(|event| event.actor == "human-UI")
        .cloned()
        .collect();
    let agent_events: Vec<_> = changes
        .iter()
        .filter(|event| event.actor == "Overseer-Agent")
        .cloned()
        .collect();
    assert_eq!(changes.len(), 6, "three audited changes per path, none missing");
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "Overseer-Agent");

    // The pinned D2 frame shape: created → updated (the CHANGED fields only)
    // → removed (the full field set — the only record).
    let ui_frames = parity::frames(&ui_events);
    let actions: Vec<String> = ui_frames
        .iter()
        .map(|frame| {
            let detail: serde_json::Value = serde_json::from_str(&frame.detail).expect("the detail is JSON");
            detail["action"].as_str().expect("the action is pinned").to_string()
        })
        .collect();
    assert_eq!(
        actions,
        ["created", "updated", "removed"],
        "the registry pilot's audit shape drifted from the pinned contract"
    );
    let updated_detail: serde_json::Value = serde_json::from_str(&ui_frames[1].detail).expect("the detail is JSON");
    assert_eq!(
        updated_detail["fields"],
        json!({ "role": "the reviewer" }),
        "the update's audit carries the changed fields only"
    );
}

/// Seeds the recovery pilots' pre-state: one ticket's OWNING run (role
/// `None`) on a given session — repository-level (the established pre-state
/// fixture pattern; the API's creation path would spawn, and these pilots
/// drive the recovery endpoints, not the spawn).
async fn seed_owning_run(reference: &str, session: &str) {
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.to_string(),
            role: None,
            session_name: owning_session_name(reference),
            opencode_session_id: Some(session.to_string()),
        })
        .await
        .unwrap();
}

/// One ticket's run records in their cross-chain-comparable shape: role,
/// session NAME (normalized — the owning session name embeds the minted
/// reference), status, tab presence, session presence, owning flag. The
/// db_id/ticket_reference are per-chain ordinals (excluded, exactly like the
/// harness's reference normalization); D8's name reuse makes the session
/// name the comparable identity within a chain.
async fn run_shapes(reference: &str) -> Vec<(Option<String>, String, RunStatus, bool, bool, bool)> {
    AgentRunRepository
        .for_ticket(reference)
        .await
        .unwrap()
        .iter()
        .map(|run| {
            (
                run.role.map(|role| role.display_name().to_string()),
                parity::normalize_refs(&run.session_name),
                run.status,
                run.herdr_tab.is_some(),
                run.opencode_session_id.is_some(),
                run.role.is_none(),
            )
        })
        .collect()
}

/// The reconnect-session pilot (add-session-recovery task 6.1): the launch
/// menu's Reconnect via BOTH channels on equivalent state — identical ticket
/// snapshots + identical run shapes (the tab attached, the session untouched)
/// + identical event-log shape (`ticket_created` + `session_recovered`),
/// only the actor differing. Hermetic (the module doc's fixture).
#[laravel::test(app = app_recovery)]
async fn the_reconnect_session_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    essential_config::seed().await;
    parity::scoped_token(
        "contract-recovery-agent",
        RECOVERY_TOKEN,
        &["tickets:write", "actor:kanbyte-agent"],
    )
    .await;

    // Chain A — the UI path (no bearer token ⇒ HumanUi, gap G5).
    app.post("/api/tickets")
        .json(json!({
            "title": "recovery parity pilot",
            "description": "the dual-path reconnect pilot",
            "tags": ["parity"],
        }))
        .await
        .assert_created();
    seed_owning_run("KB-1", "ses_live").await;
    app.post("/api/tickets/KB-1/reconnect-session")
        .json(json!({}))
        .await
        .assert_ok();

    // Chain B — the agent API path (scoped token ⇒ Kanbyte agent) on
    // equivalent state: identical input, references shifted by one.
    app.post("/api/tickets")
        .token(RECOVERY_TOKEN)
        .json(json!({
            "title": "recovery parity pilot",
            "description": "the dual-path reconnect pilot",
            "tags": ["parity"],
        }))
        .await
        .assert_created();
    seed_owning_run("KB-2", "ses_live").await;
    app.post("/api/tickets/KB-2/reconnect-session")
        .token(RECOVERY_TOKEN)
        .json(json!({}))
        .await
        .assert_ok();

    // Identical resulting state: the tickets' snapshots (unchanged by a
    // reconnect — it rebinds, it does not mutate the ticket) AND the runs'
    // shapes (the tab attached on both sides).
    assert_eq!(
        parity::ticket_snapshots(&["KB-1".to_string()]).await,
        parity::ticket_snapshots(&["KB-2".to_string()]).await,
        "the reconnect produced different ticket state on the two paths"
    );
    assert_eq!(
        run_shapes("KB-1").await,
        run_shapes("KB-2").await,
        "the reconnect produced different run state on the two paths"
    );

    // Identical event-log shape, only the actor differing (api-parity R2).
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events = parity::chain_events(&all, &["KB-1".to_string()]);
    let agent_events = parity::chain_events(&all, &["KB-2".to_string()]);
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "KanByte agent");

    let ui_frames = parity::frames(&ui_events);
    let kinds: Vec<&str> = ui_frames.iter().map(|frame| frame.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["ticket_created", "session_recovered"],
        "the reconnect pilot's event shape drifted from the pinned contract"
    );
}

/// The restart-session pilot (add-session-recovery task 6.1): the launch
/// menu's Start-new-session via BOTH channels on equivalent state — the old
/// run record STAYS (D4), the fresh run re-pairs carrying the ticket history
/// and REUSING the session name (D8), no model chosen (the pin chain resolves
/// — the fixture blanks `OPENCODE_MODEL`, so the event carries no model on
/// either side). Identical ticket snapshots + run shapes + event-log shape,
/// only the actor differing. Hermetic (the module doc's fixture).
#[laravel::test(app = app_recovery)]
async fn the_restart_session_pilot_ui_and_agent_paths_differ_only_in_actor(app: Application) {
    essential_config::seed().await;
    parity::scoped_token(
        "contract-recovery-agent",
        RECOVERY_TOKEN,
        &["tickets:write", "actor:kanbyte-agent"],
    )
    .await;

    // Chain A — the UI path (no bearer token ⇒ HumanUi, gap G5).
    app.post("/api/tickets")
        .json(json!({
            "title": "recovery parity pilot",
            "description": "the dual-path restart pilot",
            "tags": ["parity"],
        }))
        .await
        .assert_created();
    // The old run's session is GONE (the shim's rule) — the realistic
    // restart target; the restart does not probe it (a fresh session).
    seed_owning_run("KB-1", "ses_gone").await;
    app.post("/api/tickets/KB-1/restart-session")
        .json(json!({}))
        .await
        .assert_ok();

    // Chain B — the agent API path (scoped token ⇒ Kanbyte agent) on
    // equivalent state: identical input, references shifted by one.
    app.post("/api/tickets")
        .token(RECOVERY_TOKEN)
        .json(json!({
            "title": "recovery parity pilot",
            "description": "the dual-path restart pilot",
            "tags": ["parity"],
        }))
        .await
        .assert_created();
    seed_owning_run("KB-2", "ses_gone").await;
    app.post("/api/tickets/KB-2/restart-session")
        .token(RECOVERY_TOKEN)
        .json(json!({}))
        .await
        .assert_ok();

    // Identical resulting state: the tickets' snapshots (unchanged — the
    // restart re-pairs runs, it does not mutate the ticket) AND the runs'
    // shapes: TWO runs per chain (the old record stays), the new run
    // reusing the session name (D8) on the shim's deterministic fresh
    // session, both carrying the tab.
    assert_eq!(
        parity::ticket_snapshots(&["KB-1".to_string()]).await,
        parity::ticket_snapshots(&["KB-2".to_string()]).await,
        "the restart produced different ticket state on the two paths"
    );
    assert_eq!(run_shapes("KB-1").await.len(), 2, "the old run record stays (D4)");
    assert_eq!(
        run_shapes("KB-1").await,
        run_shapes("KB-2").await,
        "the restart produced different run state on the two paths"
    );

    // Identical event-log shape, only the actor differing (api-parity R2).
    let all = EventLogService::new().all_events().await.unwrap();
    let ui_events = parity::chain_events(&all, &["KB-1".to_string()]);
    let agent_events = parity::chain_events(&all, &["KB-2".to_string()]);
    parity::assert_dual_path_parity(&ui_events, "human-UI", &agent_events, "KanByte agent");

    let ui_frames = parity::frames(&ui_events);
    let kinds: Vec<&str> = ui_frames.iter().map(|frame| frame.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["ticket_created", "session_recovered"],
        "the restart pilot's event shape drifted from the pinned contract"
    );
}
