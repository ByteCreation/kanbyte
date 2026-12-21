//! Pipeline trigger handlers (Phase E-1a; task 5.1; pipeline-orchestration
//! R1–R6): the green-light gate + the chain triggers (create-spec,
//! create-tasks, go, brief-restart) + the stage-outcome endpoints (Phase
//! E-1b: review-outcome, test-outcome, execution-complete — the agent API can
//! drive the pipeline past Review/Test to Done). Every trigger maps 1:1 to a
//! [`PipelineEngine`](crate::application::pipeline::PipelineEngine) entry
//! point with the request's actor channel — the dual-channel rule (R6): the
//! Web UI button path (no token ⇒ HumanUi) and the Overseer/KanByte agent
//! API path (scoped token ⇒ its channel) produce identical state and event
//! shape, differing only in the recorded actor.

use laravel::http::Created;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::live_spawn::LiveSpawnService;
use crate::application::pipeline::{PipelineEngine, StageOutcome};
use crate::domain::{Stage, TodoId};
use crate::http::handlers::serializers::ticket_json;
use crate::http::middleware::authenticated_actor;

/// Brief-restart input (ticket-lifecycle R7): everything learned so far,
/// seeded into the new Brief ticket.
#[laravel::input]
#[validate(anyone)]
pub struct BriefRestart {
    #[validate(required)]
    pub learnings: String,
}

/// Stage-outcome input (pipeline-orchestration R3): the Review/Test-stage
/// decision. `outcome` is `advance` (generate the next stage ticket — Test
/// for Review, Done for Test) or `rework` (generate a rework Tasks ticket:
/// `summary` seeds its artifact; `findings` are the finding todo ids that
/// caused the rework — the engine requires at least one, and every finding
/// gains a lineage-linked todo on the rework ticket).
#[laravel::input]
#[validate(anyone)]
pub struct StageOutcomeInput {
    #[validate(required)]
    pub outcome: String,
    pub summary: Option<String>,
    #[serde(default)]
    pub findings: Vec<String>,
}

/// Maps the input to the engine's [`StageOutcome`]: unknown outcomes and
/// reworks without a summary refuse (422). The engine enforces the
/// remaining rules (findings non-empty — 422; finding todos exist — 404).
fn parse_outcome(input: StageOutcomeInput) -> laravel::Result<StageOutcome> {
    match input.outcome.as_str() {
        "advance" => Ok(StageOutcome::Advance),
        "rework" => {
            let summary = input.summary.ok_or_else(|| {
                laravel::abort_with(
                    422,
                    "a rework outcome requires a summary — it seeds the rework ticket's artifact",
                )
            })?;
            Ok(StageOutcome::Rework {
                summary,
                findings: input.findings.into_iter().map(TodoId::new).collect(),
            })
        }
        other => Err(laravel::abort_with(
            422,
            format!("unknown stage outcome {other} — expected \"advance\" or \"rework\""),
        )),
    }
}

/// `POST /api/tickets/{reference}/green-light` — the human green-light gate
/// (pipeline-orchestration R2; board-ui R5). Idempotent: a retry on an
/// already-green-lit ticket never duplicates the gate event. 409 unless the
/// ticket is a Pending Brief.
pub async fn green_light(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = PipelineEngine::new().green_light(&reference, actor).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/create-spec` — generates the Spec ticket
/// and closes the Brief. GATED: refused (422 + refusal event) without the
/// human green light; 409 on Done/inactive tickets.
pub async fn create_spec(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = PipelineEngine::new().create_spec(&reference, actor).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/create-tasks` — generates the Tasks ticket
/// and closes the Spec (ungated).
pub async fn create_tasks(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = PipelineEngine::new().create_tasks(&reference, actor).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/go` — starts the current stage's execution
/// (board-ui R3): marks the ticket in-progress until its successor is
/// generated. Tasks/Review/Test tickets only. After the transition commits,
/// the live agent spawn runs (add-live-agent-spawn L1): fail-soft by
/// contract — its result never fails this request (a spawn failure is
/// audited on the ticket instead).
pub async fn go(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = PipelineEngine::new().start_execution(&reference, actor).await?;
    let _ = LiveSpawnService::new().try_spawn(&reference, actor).await;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/brief-restart` — the Brief action
/// (ticket-lifecycle R7): generates a NEW Brief ticket seeded with the
/// learnings + the full chain inventory, preserving every existing ticket.
/// 409 on Done tickets (terminal).
pub async fn brief_restart(
    Params(reference): Params<String>,
    Valid(input): Valid<BriefRestart>,
) -> laravel::Result<Created<Value>> {
    let actor = authenticated_actor()?;
    let brief = PipelineEngine::new()
        .restart_via_brief(&reference, &input.learnings, actor)
        .await?;
    Ok(Created(json!({ "ticket": ticket_json(&brief) })))
}

/// `POST /api/tickets/{reference}/review-outcome` — the Review-stage decision
/// (pipeline-orchestration R3): `advance` generates the Test ticket and closes
/// the Review ticket; `rework` generates a rework Tasks ticket carrying the
/// findings (lineage-linked todos) and closes the Review ticket. The deciding
/// actor's channel is recorded on every event of the transition (R6). 409 on
/// Done (terminal); 422 on a non-Review ticket or an invalid outcome.
pub async fn review_outcome(
    Params(reference): Params<String>,
    Valid(input): Valid<StageOutcomeInput>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let outcome = parse_outcome(input)?;
    let ticket = PipelineEngine::new()
        .record_review_outcome(&reference, outcome, actor)
        .await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/test-outcome` — the Test-stage decision
/// (pipeline-orchestration R3): `advance` generates the Done ticket — born
/// terminal (ticket-lifecycle R5) — and closes the Test ticket; `rework`
/// generates a rework Tasks ticket carrying the failed-test findings. 409 on
/// Done; 422 on a non-Test ticket or an invalid outcome.
///
/// Chain close (add-agent-lifecycle-archive): when the Done ticket is born,
/// the chain's owning agent sessions soft-archive through the OpenCode
/// OpenAPI — fail-soft by contract (the transition's own response and events
/// stand either way).
pub async fn test_outcome(
    Params(reference): Params<String>,
    Valid(input): Valid<StageOutcomeInput>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let outcome = parse_outcome(input)?;
    let ticket = PipelineEngine::new()
        .record_test_outcome(&reference, outcome, actor)
        .await?;
    if ticket.stage == Stage::Done {
        LiveSpawnService::new()
            .archive_chain_owning_sessions(&reference, actor)
            .await;
    }
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/execution-complete` — the auto-advance
/// driver (pipeline-orchestration R4): reports the Tasks-stage execution
/// complete. Refused (422 + [`stage_action_refused`] event) while any
/// actionable todo is incomplete or the ticket has no artifact — the engine
/// enforces the precondition; the reporting actor is recorded on the refusal.
/// On success the Review ticket is generated with actor `auto`. 409 on Done.
pub async fn execution_complete(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = PipelineEngine::new()
        .on_tasks_execution_complete(&reference, actor)
        .await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}
