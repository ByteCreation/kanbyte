//! Pipeline trigger handlers (Phase E-1a; task 5.1; pipeline-orchestration
//! R1–R6): the green-light gate + the chain triggers (create-spec,
//! create-tasks, go, brief-restart). Every trigger maps 1:1 to a
//! [`PipelineEngine`](crate::application::pipeline::PipelineEngine) entry
//! point with the request's actor channel — the dual-channel rule (R6): the
//! Web UI button path (no token ⇒ HumanUi) and the Overseer/KanByte agent
//! API path (scoped token ⇒ its channel) produce identical state and event
//! shape, differing only in the recorded actor.

use laravel::http::Created;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::pipeline::PipelineEngine;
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
/// generated. Tasks/Review/Test tickets only.
pub async fn go(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = PipelineEngine::new().start_execution(&reference, actor).await?;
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
