use laravel::console::{Console, command};

use crate::application::agent_supervisor::AgentSupervisorService;
use crate::domain::Actor;
use crate::infra::opencode::OpenCodeAdapter;

/// The supervisor sweep (agent-integration R6–R7; task 4.5): marks every
/// active run silent beyond the heartbeat timeout as stalled (surfacing the
/// stall on the card's history), then takes one recovery step per stalled run
/// — nudge first, regenerate when unresponsive; gated stops are never
/// recovered. Every attempt is logged.
///
/// Scheduled at MINUTE granularity (`src/console/mod.rs`): `schedule:work`
/// invokes `schedule:run` every minute, UTC evaluation. NO BACKFILL (reviewer
/// C5d): the scheduler evaluates only the current minute — missed minutes
/// during downtime are never processed retroactively; a silent run is marked
/// once, at the first sweep after the timeout elapses. All timestamps UTC.
#[command("kanbyte:sweep")]
async fn sweep(console: &mut Console) -> laravel::Result<()> {
    let supervisor = AgentSupervisorService::new();
    let mut driver = OpenCodeAdapter::from_config();
    let now = std::time::SystemTime::now();

    let stalled = supervisor.sweep_stalls(now, Actor::Auto).await?;
    let recovered = supervisor.recover_stalled_runs(&mut driver, now, Actor::Auto).await?;

    console.line(format!("kanbyte:sweep — {} run(s) newly stalled", stalled.len()));
    for run in &stalled {
        console.line(format!("  stalled: {} ({})", run.session_name, run.ticket_reference));
    }
    for outcome in &recovered {
        console.line(format!("  recovery: {outcome}"));
    }
    Ok(())
}
