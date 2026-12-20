//! Agent-run handlers (Phase E-1b; task 5.1; agent-integration R6): the
//! heartbeat endpoint — the liveness signal the supervisor sweep measures
//! silence against. Run lifecycle (acceptance, roster, archival) and
//! supervision (sweep, recovery, pause/resume) stay service-level; the API
//! surface this part adds is the heartbeat an executing agent sends.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::agent_supervisor::AgentSupervisorService;
use crate::http::handlers::serializers::run_json;
use crate::http::middleware::authenticated_actor;

/// `POST /api/agent-runs/{id}/heartbeat` — records a heartbeat on the run
/// (counter bump + UTC wall-clock stamp; heartbeats are run state, NOT
/// events). The one exception (agent-integration R7 nudge-response): a
/// STALLED run that heartbeats again has answered the nudge — it resumes
/// (Active) and the recovery is logged as resolved. 422 on paused/completed
/// runs; 404 on an unknown run id.
pub async fn heartbeat(Params(id): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    // A non-numeric id cannot name a run (the ids are database integers).
    let run_db_id: i64 = id
        .parse()
        .map_err(|_| laravel::abort_with(404, format!("agent run {id} does not exist")))?;
    let run = AgentSupervisorService::new().record_heartbeat(run_db_id, actor).await?;
    Ok(Json(json!({ "run": run_json(&run) })))
}
