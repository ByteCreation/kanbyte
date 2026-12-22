//! Phase E-1b gate — agent heartbeat endpoint (task 5.1; agent-integration
//! R6): the liveness signal executing agents send. An ACTIVE run's heartbeat
//! bumps the counter (run state, NOT events); a STALLED run heartbeating has
//! answered the nudge — it resumes and the recovery is logged as resolved;
//! paused/completed runs refuse (422). Scope: `runs:write` (additive
//! vocabulary — documented decision).
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{RunStatus, Stage, owning_session_name};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

/// Fake, non-secret placeholder token values (reviewer N2).
const RUNS_TOKEN: &str = "fake-test-token-heartbeat-agent-00000000000000000000";
const TICKETS_TOKEN: &str = "fake-test-token-heartbeat-tickets-only-0000000";

/// A ticket + an owning run (the acceptance pairing record); returns the run
/// db id.
async fn ticket_with_run() -> (String, i64) {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "heartbeat work".to_string(),
            description: String::new(),
            stage: Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap();
    let run = AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: ticket.reference.to_string(),
            role: None,
            session_name: owning_session_name(&ticket.reference),
            opencode_session_id: Some("session-abc".to_string()),
        })
        .await
        .unwrap();
    (ticket.reference.to_string(), run.db_id)
}

#[laravel::test]
async fn an_active_run_heartbeats_without_an_event(app: Application) {
    let (reference, run_id) = ticket_with_run().await;

    // The heartbeat bumps the liveness counter (run state, NOT events — R1
    // does not list heartbeats as a captured category).
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .await
        .assert_ok()
        .assert_json(json!({ "run": { "db_id": run_id, "status": "active", "heartbeat_count": 1 } }));
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .await
        .assert_ok()
        .assert_json(json!({ "run": { "heartbeat_count": 2 } }));

    // No event per heartbeat (the ticket's history is unchanged).
    let events = EventLogService::new().events_for(&reference).await.unwrap();
    assert!(events.is_empty());
}

#[laravel::test]
async fn a_stalled_run_resumes_and_logs_the_resolution(app: Application) {
    let (reference, run_id) = ticket_with_run().await;
    AgentRunRepository.set_status(run_id, RunStatus::Stalled).await.unwrap();

    // A stalled run heartbeating = the nudge answered: it resumes (Active)...
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .await
        .assert_ok()
        .assert_json(json!({ "run": { "status": "active" } }));

    // ...and the recovery is logged as resolved (the R7 exception to
    // "heartbeats are not events").
    let events = EventLogService::new().events_for(&reference).await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "stall_recovery_attempted");
    assert!(events[0].detail.contains("resolved"));
    assert_eq!(events[0].actor, "human-UI");
}

#[laravel::test]
async fn paused_and_completed_runs_refuse_the_heartbeat(app: Application) {
    let (_, run_id) = ticket_with_run().await;

    AgentRunRepository.set_status(run_id, RunStatus::Paused).await.unwrap();
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .await
        .assert_status(422);

    AgentRunRepository
        .set_status(run_id, RunStatus::Completed)
        .await
        .unwrap();
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn unknown_runs_report_404(app: Application) {
    app.post("/api/agent-runs/999/heartbeat").await.assert_status(404);
    // A non-numeric id cannot name a run.
    app.post("/api/agent-runs/not-a-number/heartbeat")
        .await
        .assert_status(404);
}

#[laravel::test]
async fn the_heartbeat_follows_the_auth_contract(app: Application) {
    let (_, run_id) = ticket_with_run().await;

    AgentTokenRepository
        .create("runs-agent", RUNS_TOKEN, vec!["runs:write".to_string()])
        .await
        .unwrap();
    AgentTokenRepository
        .create("tickets-only", TICKETS_TOKEN, vec!["tickets:write".to_string()])
        .await
        .unwrap();

    // Invalid token ⇒ 401.
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .token("fake-test-token-never-issued-0000000000000000000000000000")
        .await
        .assert_status(401);
    // Insufficient scope ⇒ 403 (heartbeats are run writes, not ticket writes).
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .token(TICKETS_TOKEN)
        .await
        .assert_status(403);
    // The declared scope heartbeats.
    app.post(format!("/api/agent-runs/{run_id}/heartbeat"))
        .token(RUNS_TOKEN)
        .await
        .assert_ok();
}
