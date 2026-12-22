//! add-settings-page task 3.3 — the no-restart proof (D4): every consumer
//! resolves settings PER USE through [`SettingsService`], so a db override
//! takes effect on the next use WITHOUT restarting the server.
//!
//! Both tests start an app whose env tier says one thing, write a db
//! override through the settings service, and assert the NEXT use observes
//! the override — no process boundary anywhere in the test.
//!
//! 1. The live-spawn gate: the app's env forces `KANBYTE_LIVE_SPAWN=false`
//!    (the testing default); a db override flips it on, and the dead-port
//!    canary (`agent_spawn_failed`) proves the gate read the override — a
//!    gate still on the env tier would have returned before any spawn.
//! 2. The stall sweep: the env tier's heartbeat timeout is the 300s default;
//!    a db override drops it to 1s, and a 10s-silent run is marked STALLED —
//!    at the env tier the same run would not be near the threshold.

use std::time::{Duration, SystemTime};

use laravel::Application;

use app::application::event_log::EventLogService;
use app::application::live_spawn::LiveSpawnService;
use app::application::settings::SettingsService;
use app::domain::{Actor, EventKind, RunStatus, owning_session_name};
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

/// The flag-off app: the env tier says the gate is OFF and the OpenCode
/// endpoint is dead — any spawn that ran anyway would fail fast and leave an
/// `agent_spawn_failed` event (the canary).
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
            description: "the no-restart test's ticket".to_string(),
            stage: app::domain::Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap()
        .reference
}

/// Task 3.3 — the live-spawn gate reads its setting per use: the env tier
/// says OFF, a db override says ON, and the very next `try_spawn` acts on
/// the override — the dead-port canary proves the gate passed and the spawn
/// was attempted (an env-tier gate would have returned silently).
#[laravel::test(app = app_flag_off_dead_port)]
async fn a_db_override_flips_the_live_spawn_gate_without_a_restart(_app: Application) {
    // The env tier: the gate is off.
    assert!(!SettingsService::new().live_spawn().await.unwrap());

    // The override lands through the settings API's own service — the same
    // door `PUT /api/settings/live_spawn` uses.
    SettingsService::new()
        .set(app::domain::SettingKey::LiveSpawn, "true", Actor::HumanUi)
        .await
        .unwrap();

    // No restart: the next use reads the db tier.
    assert!(SettingsService::new().live_spawn().await.unwrap());

    let reference = tasks_ticket("override flips the gate").await;
    LiveSpawnService::new()
        .try_spawn(&reference, Actor::Auto)
        .await
        .unwrap();

    // The canary: the gate PASSED (the spawn ran), the dead-port adapter
    // failed, and the failure was audited. With the env tier's `false` the
    // gate would have returned before the adapter was ever built — no
    // `agent_spawn_failed` event.
    let failures: Vec<_> = EventLogService::new()
        .events_for(&reference)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "agent_spawn_failed")
        .collect();
    assert_eq!(
        failures.len(),
        1,
        "the gate read the db override — the spawn was attempted and failed soft"
    );
}

/// Task 3.3 — the sweep reads its timeout per use: the env tier's heartbeat
/// timeout is the 300s default; a db override drops it to 1s, and a run
/// silent for 10s is marked STALLED on the next sweep — the same run at the
/// env tier would not be near the threshold.
#[laravel::test]
async fn a_db_override_changes_the_sweep_timeout_without_a_restart(_app: Application) {
    let supervisor = app::application::agent_supervisor::AgentSupervisorService::new();
    let runs = AgentRunRepository;
    let reference = tasks_ticket("sweep timeout override").await;
    let run = runs
        .create(NewAgentRun {
            ticket_reference: reference.clone(),
            role: None,
            session_name: owning_session_name(&reference),
            opencode_session_id: Some("ses_sweep_override".to_string()),
        })
        .await
        .unwrap();

    // The env tier: 300s — a 10s-silent run is nowhere near a stall.
    let heartbeat_timeout = SettingsService::new().heartbeat_timeout().await.unwrap();
    assert_eq!(heartbeat_timeout, Duration::from_secs(300), "the env/default tier");
    let now = SystemTime::now() + Duration::from_secs(10);
    let stalled = supervisor.sweep_stalls(now, Actor::Auto).await.unwrap();
    assert!(
        stalled.is_empty(),
        "the env tier's timeout does not stall a 10s-silent run"
    );

    // The override lands; no restart — the next sweep reads it.
    SettingsService::new()
        .set(app::domain::SettingKey::HeartbeatTimeoutSeconds, "1", Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(
        SettingsService::new().heartbeat_timeout().await.unwrap(),
        Duration::from_secs(1)
    );

    let stalled = supervisor.sweep_stalls(now, Actor::Auto).await.unwrap();
    assert_eq!(stalled.len(), 1, "the sweep read the db override on its next run");
    assert_eq!(stalled[0].db_id, run.db_id);
    assert_eq!(runs.find(run.db_id).await.unwrap().unwrap().status, RunStatus::Stalled);
    let recorded = EventLogService::new().events_for(&reference).await.unwrap();
    assert!(
        recorded
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StallDetected)),
        "the stall is surfaced as an event"
    );
}
