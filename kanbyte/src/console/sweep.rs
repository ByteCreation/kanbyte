use laravel::console::{Console, command};

use crate::application::agent_supervisor::AgentSupervisorService;
use crate::application::settings::SettingsService;
use crate::domain::Actor;
use crate::infra::herdr::RealHerdr;
use crate::infra::opencode::OpenCodeAdapter;

/// The supervisor sweep (agent-integration R6–R7; task 4.5): marks every
/// active run silent beyond the heartbeat timeout as stalled (surfacing the
/// stall on the card's history), then takes one recovery step per stalled run
/// — nudge first, regenerate when unresponsive; gated stops are never
/// recovered. Every attempt is logged. Regenerated runs restore their herdr
/// tab in the ticket's workspace (add-session-recovery D5 — automatic
/// recovery is as visible as manual; fail-soft).
///
/// Scheduled at MINUTE granularity (`src/console/mod.rs`): `schedule:work`
/// invokes `schedule:run` every minute, UTC evaluation. NO BACKFILL (reviewer
/// C5d): the scheduler evaluates only the current minute — missed minutes
/// during downtime are never processed retroactively; a silent run is marked
/// once, at the first sweep after the timeout elapses. All timestamps UTC.
#[command("kanbyte:sweep")]
async fn sweep(console: &mut Console) -> laravel::Result<()> {
    let supervisor = AgentSupervisorService::new();
    // The driver's endpoint + model resolve per use (add-settings-page task
    // 3.3); the sweep's timeouts resolve inside the supervisor service. The
    // herdr port resolves per use too (the regeneration tab leg, D5).
    let settings = SettingsService::new();
    let mut driver =
        OpenCodeAdapter::from_resolved(settings.opencode_api_url().await?, settings.opencode_model().await?);
    let mut herdr = RealHerdr::new(settings.herdr_bin().await?);
    let now = std::time::SystemTime::now();

    let stalled = supervisor.sweep_stalls(now, Actor::Auto).await?;
    let recovered = supervisor
        .recover_stalled_runs(&mut driver, &mut herdr, now, Actor::Auto)
        .await?;

    console.line(format!("kanbyte:sweep — {} run(s) newly stalled", stalled.len()));
    for run in &stalled {
        console.line(format!("  stalled: {} ({})", run.session_name, run.ticket_reference));
    }
    for outcome in &recovered {
        console.line(format!("  recovery: {outcome}"));
    }
    Ok(())
}
