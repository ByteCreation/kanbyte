//! Session-recovery endpoint gate (add-session-recovery task 2.2): the
//! launch menu's two parity endpoints — `POST /api/tickets/{ref}/reconnect-
//! session` + `POST /api/tickets/{ref}/restart-session` — with every branch:
//! 403 insufficient scope, 404 unknown ticket/run/foreign run/no owning run,
//! 409 Done + unavailable/sessionless reconnect, 422 malformed model +
//! inactive ticket, the happy paths (rebind / fresh re-pair), reconnect
//! idempotency, and the `session_recovered` events (both actions, the actor
//! channel).
//!
//! HERMETIC (the change's isolation contract): the OpenCode endpoint is a
//! rule-based shim (`session_recovery/support.rs` — the developer's `.env`
//! server is never touched), `HERDR_BIN` is a DEAD path (the real adapter
//! degrades to synthetic handles; the DB tab records still attach — what the
//! assertions read), and `KANBYTE_LIVE_SPAWN` stays off. No live agent, no
//! real herdr workspace or tab.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::application::settings::SettingsService;
use app::domain::{Actor, RunStatus, SettingKey, Stage, SubAgentRole, TicketStatus, owning_session_name};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::events::StoredEvent;
use app::infra::sqlite::runs::{AgentRunRepository, AgentRunView, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

#[path = "session_recovery/support.rs"]
mod support;

use support::app_recovery;

/// Fake, non-secret placeholder token values (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-session-recovery-agent-00000000000";
const READ_ONLY_TOKEN: &str = "fake-test-token-session-recovery-read-00000000000";

/// A token row with the given scopes (the auth middleware reads it).
async fn token_row(name: &str, token: &str, scopes: Vec<&str>) {
    AgentTokenRepository
        .create(name, token, scopes.into_iter().map(String::from).collect())
        .await
        .unwrap();
}

/// A ticket created through the repository (the API's creation would spawn —
/// the gate is off here either way; the repository row is the fixture's shape).
async fn ticket(stage: Stage) -> String {
    TicketRepository
        .create(NewTicket {
            title: "session recovery fixture".to_string(),
            description: String::new(),
            stage,
            tags: vec![],
        })
        .await
        .unwrap()
        .reference
}

/// Seeds one run on a ticket (the owning run by default — role `None`).
async fn seed_run(reference: &str, role: Option<SubAgentRole>, session: Option<&str>) -> AgentRunView {
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: reference.to_string(),
            role,
            session_name: match role {
                None => owning_session_name(reference),
                Some(_) => format!("{reference} Tasks TASK-EXECUTOR"),
            },
            opencode_session_id: session.map(str::to_string),
        })
        .await
        .unwrap()
}

/// The ticket's `session_recovered` events, in append order.
async fn recovery_events(reference: &str) -> Vec<StoredEvent> {
    EventLogService::new()
        .events_for(reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "session_recovered")
        .collect()
}

/// The event detail parsed as JSON (the D8 wire shape).
fn detail_json(event: &StoredEvent) -> serde_json::Value {
    serde_json::from_str(&event.detail).expect("the event detail is JSON")
}

#[laravel::test(app = app_recovery)]
async fn reconnect_rebinds_an_available_session_and_logs_the_event(app: Application) {
    let reference = ticket(Stage::Tasks).await;
    let run = seed_run(&reference, None, Some("ses_live")).await;

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "run": { "db_id": run.db_id, "has_tab": true, "owning": true } }));

    // The run carries the tab handle (the dead-herdr rung attaches its
    // synthetic one — the DB record is the assertion).
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert!(runs[0].herdr_tab.is_some(), "the run carries the reconnected tab");

    // ONE session_recovered event, the D3 shape, on the HumanUi channel.
    let events = recovery_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].actor, "human-UI");
    assert_eq!(
        detail_json(&events[0]),
        json!({ "action": "reconnected", "run_id": run.db_id, "session_id": "ses_live" })
    );
}

#[laravel::test(app = app_recovery)]
async fn reconnect_is_an_idempotent_no_op_when_the_run_is_already_bound(app: Application) {
    // D3: already bound + available → success no-op — no duplicate tab, no
    // duplicate event.
    let reference = ticket(Stage::Tasks).await;
    let run = seed_run(&reference, None, Some("ses_live")).await;

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({}))
        .await
        .assert_ok();
    let first = AgentRunRepository.for_ticket(&reference).await.unwrap();

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({ "run_id": run.db_id }))
        .await
        .assert_ok()
        .assert_json(json!({ "run": { "db_id": run.db_id, "has_tab": true } }));
    let second = AgentRunRepository.for_ticket(&reference).await.unwrap();

    assert_eq!(first[0].herdr_tab, second[0].herdr_tab, "the tab is not re-opened");
    assert_eq!(recovery_events(&reference).await.len(), 1, "no duplicate event");
}

#[laravel::test(app = app_recovery)]
async fn reconnect_refuses_unavailable_and_sessionless_runs_with_409(app: Application) {
    let reference = ticket(Stage::Tasks).await;
    // The shim's rule-based ids: `_gone` → 404 (missing), `_archived` → the
    // archive stamp; both read UNAVAILABLE (D1) and refuse reconnect (D2).
    let gone = seed_run(&reference, None, Some("ses_gone")).await;
    let archived = seed_run(&reference, Some(SubAgentRole::TaskExecutor), Some("ses_archived")).await;
    let sessionless = seed_run(&reference, Some(SubAgentRole::TaskExecutor), None).await;

    for run in [&gone, &archived] {
        app.post(format!("/api/tickets/{reference}/reconnect-session"))
            .json(json!({ "run_id": run.db_id }))
            .await
            .assert_status(409);
    }
    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({ "run_id": sessionless.db_id }))
        .await
        .assert_status(409);

    // No tab, no event: the refusal produces nothing (the UI offers restart).
    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert!(runs.iter().all(|run| run.herdr_tab.is_none()));
    assert!(recovery_events(&reference).await.is_empty());
}

#[laravel::test(app = app_recovery)]
async fn restart_re_pairs_a_fresh_session_as_a_new_run_carrying_the_history(app: Application) {
    // D4: the old run record STAYS; the new run carries the same ticket
    // reference + role + the run's EXISTING session name (the name reuse is
    // intentional — D8), a fresh session (the shim's deterministic id), and
    // the herdr tab (fail-soft; the dead rung still records it).
    let reference = ticket(Stage::Tasks).await;
    let old = seed_run(&reference, None, Some("ses_gone")).await;

    let response = app
        .post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({}))
        .await
        .assert_ok()
        .json();
    let new_run = &response["run"];
    assert_eq!(new_run["db_id"].as_i64(), Some(old.db_id + 1));
    assert_eq!(new_run["session_name"].as_str(), Some(old.session_name.as_str()));
    assert_eq!(new_run["has_tab"].as_bool(), Some(true));

    let runs = AgentRunRepository.for_ticket(&reference).await.unwrap();
    assert_eq!(runs.len(), 2, "the old run record stays (history)");
    assert_eq!(runs[0].db_id, old.db_id);
    assert_eq!(runs[0].session_name, runs[1].session_name, "the name is reused (D8)");
    assert_eq!(runs[1].opencode_session_id.as_deref(), Some("ses_new"));
    assert_eq!(runs[1].status, RunStatus::Active);
    assert!(runs[1].herdr_tab.is_some());

    // ONE session_recovered event, the D4 shape — no model (the pin chain
    // fell through to the server default: the fixture blanks OPENCODE_MODEL).
    let events = recovery_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].actor, "human-UI");
    assert_eq!(
        detail_json(&events[0]),
        json!({ "action": "restarted", "run_id": old.db_id + 1, "session_id": "ses_new" })
    );
}

#[laravel::test(app = app_recovery)]
async fn restart_records_the_chosen_model_and_refuses_malformed_ones_with_422(app: Application) {
    let reference = ticket(Stage::Tasks).await;
    seed_run(&reference, None, Some("ses_gone")).await;

    // A well-formed pin rides the event detail.
    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({ "model": "llama-local/qwen4-35b-a3b-strata" }))
        .await
        .assert_ok();
    let events = recovery_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        detail_json(&events[0])["model"].as_str(),
        Some("llama-local/qwen4-35b-a3b-strata")
    );

    // The registry's pin rule is the ONE rule: a non-empty malformed shape
    // (no slash) → 422, no event, no new run. (An EMPTY/blank model never
    // reaches the rule — the framework's empty-clears convention decodes it
    // to `None`, the pin chain's "no choice" — same as absent.)
    let runs_before = AgentRunRepository.for_ticket(&reference).await.unwrap().len();
    for model in ["no-slash-here", "also-no-slash"] {
        app.post(format!("/api/tickets/{reference}/restart-session"))
            .json(json!({ "model": model }))
            .await
            .assert_status(422);
    }
    assert_eq!(
        AgentRunRepository.for_ticket(&reference).await.unwrap().len(),
        runs_before,
        "the malformed models produced no runs"
    );
    assert_eq!(
        recovery_events(&reference).await.len(),
        1,
        "no event for the refused models"
    );
}

#[laravel::test(app = app_recovery)]
async fn restart_without_a_model_resolves_the_pin_chain(app: Application) {
    // D4's chain: the ticket's ASSIGNED agent's registry pin wins (the front
    // tier — add-agent-registry D3); the event records the resolved model.
    let reference = ticket(Stage::Tasks).await;
    seed_run(&reference, None, Some("ses_gone")).await;

    app.post("/api/agents")
        .json(json!({ "name": "ada", "role": "the builder", "model": "provider/ada-pin" }))
        .await
        .assert_created();
    app.post(format!("/api/tickets/{reference}/assign-agent"))
        .json(json!({ "agent": "ada" }))
        .await
        .assert_ok();

    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({}))
        .await
        .assert_ok();

    let events = recovery_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        detail_json(&events[0])["model"].as_str(),
        Some("provider/ada-pin"),
        "the assigned agent's pin leads the chain"
    );
}

#[laravel::test(app = app_recovery)]
async fn restart_threads_the_tickets_current_stage_model(app: Application) {
    // refine-settings-prompts-and-stage-models (F2-A): the stage threads
    // through EVERY resolution site — the restarted session belongs to the
    // ticket's CURRENT stage, so its prompt file's F1-A frontmatter model
    // tops the pin chain (no body `model` chosen).
    let dir = std::env::temp_dir().join(format!("kanbyte-restart-stage-model-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("kanbyte/prompts")).unwrap();
    std::fs::write(
        dir.join("kanbyte/prompts/tasks.md"),
        "---\nmodel: provider/stage-model\n---\n\nthe tasks prompt",
    )
    .unwrap();
    SettingsService::new()
        .set(SettingKey::ProjectDir, dir.to_string_lossy().as_ref(), Actor::HumanUi)
        .await
        .unwrap();
    let reference = ticket(Stage::Tasks).await;
    seed_run(&reference, None, Some("ses_gone")).await;

    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({}))
        .await
        .assert_ok();

    let events = recovery_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        detail_json(&events[0])["model"].as_str(),
        Some("provider/stage-model"),
        "the ticket's current stage's selected model fronts the pin chain"
    );
}

#[laravel::test(app = app_recovery)]
async fn done_tickets_refuse_both_recovery_endpoints_with_409(app: Application) {
    // Done is terminal (D2 — the require_actionable pattern): both doors
    // refuse; no tab, no event.
    let reference = ticket(Stage::Done).await;
    TicketRepository
        .set_status(&reference, TicketStatus::Done)
        .await
        .unwrap();
    seed_run(&reference, None, Some("ses_live")).await;

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({}))
        .await
        .assert_status(409);
    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({}))
        .await
        .assert_status(409);

    assert!(recovery_events(&reference).await.is_empty());
}

#[laravel::test(app = app_recovery)]
async fn unknown_tickets_runs_and_foreign_runs_404(app: Application) {
    let reference = ticket(Stage::Tasks).await;
    let run = seed_run(&reference, None, Some("ses_live")).await;
    let other = ticket(Stage::Tasks).await;
    let foreign = seed_run(&other, None, Some("ses_live")).await;

    // Unknown ticket.
    app.post("/api/tickets/KB-999/reconnect-session")
        .json(json!({}))
        .await
        .assert_status(404);
    app.post("/api/tickets/KB-999/restart-session")
        .json(json!({}))
        .await
        .assert_status(404);
    // Unknown run on a known ticket.
    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({ "run_id": 9999 }))
        .await
        .assert_status(404);
    // A run that belongs to ANOTHER ticket (D2 — the run must belong).
    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({ "run_id": foreign.db_id }))
        .await
        .assert_status(404);
    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({ "run_id": foreign.db_id }))
        .await
        .assert_status(404);

    // The known run still works (the 404s changed nothing).
    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({ "run_id": run.db_id }))
        .await
        .assert_ok();
}

#[laravel::test(app = app_recovery)]
async fn a_ticket_without_an_owning_run_404s(app: Application) {
    // `{run_id?}` defaults to the OWNING run (role None); a ticket with only
    // roster runs has no default target.
    let reference = ticket(Stage::Tasks).await;
    seed_run(&reference, Some(SubAgentRole::TaskExecutor), Some("ses_live")).await;

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({}))
        .await
        .assert_status(404);
    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({}))
        .await
        .assert_status(404);
}

#[laravel::test(app = app_recovery)]
async fn inactive_tickets_refuse_with_422(app: Application) {
    // Inactive (soft-deleted): restore first (the same guard family the
    // ticket-resource mutations carry).
    let reference = ticket(Stage::Tasks).await;
    seed_run(&reference, None, Some("ses_live")).await;
    TicketRepository
        .set_status(&reference, TicketStatus::Inactive)
        .await
        .unwrap();

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .json(json!({}))
        .await
        .assert_status(422);
    app.post(format!("/api/tickets/{reference}/restart-session"))
        .json(json!({}))
        .await
        .assert_status(422);
    assert!(recovery_events(&reference).await.is_empty());
}

#[laravel::test(app = app_recovery)]
async fn insufficient_scope_403s_and_the_agent_channel_records_its_actor(app: Application) {
    token_row(
        "recovery-reader",
        READ_ONLY_TOKEN,
        vec!["tickets:read"], // no tickets:write — recovery refuses
    )
    .await;
    token_row(
        "recovery-agent",
        AGENT_TOKEN,
        vec!["tickets:write", "actor:kanbyte-agent"],
    )
    .await;

    let reference = ticket(Stage::Tasks).await;
    seed_run(&reference, None, Some("ses_live")).await;

    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .token(READ_ONLY_TOKEN)
        .json(json!({}))
        .await
        .assert_status(403);
    app.post(format!("/api/tickets/{reference}/restart-session"))
        .token(READ_ONLY_TOKEN)
        .json(json!({}))
        .await
        .assert_status(403);

    // The agent channel's recovery rides its own actor (the parity invariant:
    // the same endpoint, only the actor differs).
    app.post(format!("/api/tickets/{reference}/reconnect-session"))
        .token(AGENT_TOKEN)
        .json(json!({}))
        .await
        .assert_ok();
    let events = recovery_events(&reference).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].actor, "KanByte agent");
}
