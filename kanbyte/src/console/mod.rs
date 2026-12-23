mod inspire;
mod seed_prompts;
mod setup;
mod sweep;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    // Supervisor sweep at MINUTE granularity (agent-integration R6; reviewer
    // C5d): `schedule:work` invokes `schedule:run` every minute, UTC
    // evaluation. The scheduler does NOT backfill missed minutes after
    // downtime — a silent run is marked once, at the first sweep after the
    // timeout elapses (the sweep itself never replays missed minutes).
    schedule.command("kanbyte:sweep").every_minute();
}
