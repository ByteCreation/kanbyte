//! Ticket resource handlers (Phase E-1a; task 5.1): create/list/get/update/
//! soft-delete/restore + the review-prompt channel (board-ui R4) + the
//! update-prompt channel (board-ui R3; adjudicated E2-FLAG-1). Chain
//! triggers and the green light live in [`pipeline`](super::pipeline).
//!
//! Every mutation resolves the request's actor channel through the auth
//! middleware (no token ⇒ HumanUi; valid scoped token ⇒ its agent channel)
//! and passes it to the application service — the parity invariant: the UI
//! path and the agent API path are the same route, the same handler, the
//! same service; only the actor differs.

use laravel::http::Created;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::agent_registry;
use crate::application::live_spawn::LiveSpawnService;
use crate::application::session_recovery::SessionRecoveryService;
use crate::application::settings::SettingsService;
use crate::application::tickets::TicketService;
use crate::domain::SettingKey;
use crate::http::handlers::serializers::{run_summary_json, ticket_json};
use crate::http::middleware::authenticated_actor;
use crate::infra::herdr::RealHerdr;
use crate::infra::opencode::OpenCodeAdapter;
use crate::infra::sqlite::tickets::{TicketContentUpdate, TicketRepository};

/// Ticket creation input (ticket-lifecycle R1). The unique reference is
/// minted by the persistence layer, never supplied; tags are agent-generated.
#[laravel::input]
#[validate(anyone)]
pub struct NewTicket {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(required)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Ticket content update input: every field optional, at least one required
/// (the service refuses an empty update).
#[laravel::input]
#[validate(anyone)]
pub struct UpdateTicket {
    #[validate(max_length(255))]
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

/// Review-prompt channel input (board-ui R4): the text submitted through
/// the Review link to the owning Kanbyte agent.
#[laravel::input]
#[validate(anyone)]
pub struct ReviewPrompt {
    #[validate(required)]
    pub message: String,
}

/// Update-prompt channel input (board-ui R3): the prompt the Update control
/// sends to the agent executing the ticket. Required — an empty prompt
/// refuses with 422 (the prompt must carry text).
#[laravel::input]
#[validate(anyone)]
pub struct UpdatePrompt {
    #[validate(required)]
    pub message: String,
}

/// Assign-agent input (add-agent-registry D3): the registry name to assign.
/// The empty-clears convention turns an empty string into `None` — both empty
/// and absent UNASSIGN the ticket (the control's "unassigned" choice).
#[laravel::input]
#[validate(anyone)]
pub struct AssignAgent {
    pub agent: Option<String>,
}

/// Session-recovery input (add-session-recovery D2): the optional `run_id`
/// targets one run of the ticket; absent defaults to the ticket's OWNING run
/// (role `None` — the acceptance pairing record). Both recovery endpoints
/// share the shape.
#[laravel::input]
#[validate(anyone)]
pub struct RecoverSession {
    pub run_id: Option<i64>,
}

/// Restart-session input (add-session-recovery D2/D4): the optional `model`
/// choice — a `providerID/modelID` pin (the registry's rule, validated at the
/// HTTP boundary: 422 on a malformed shape). Absent, the pin chain resolves
/// (the ticket's current stage's selected model → assigned agent's pin →
/// default assigned agent's pin → global → server default).
#[laravel::input]
#[validate(anyone)]
pub struct RestartSession {
    pub run_id: Option<i64>,
    pub model: Option<String>,
}

/// `GET /api/tickets` — every ticket (inactive included; the board filters).
pub async fn index() -> laravel::Result<Json<Value>> {
    let tickets = TicketService::new().list().await?;
    Ok(Json(json!({
        "tickets": tickets.iter().map(ticket_json).collect::<Vec<_>>(),
    })))
}

/// `GET /api/tickets/{reference}` — one ticket (404 when unknown).
pub async fn show(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let ticket = TicketService::new().get(&reference).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets` — creates the opening Brief ticket through the
/// pipeline engine (the one ticket's first stage; ticket-lifecycle). Ticket
/// creation is a config-DEPENDENT action (enforce-config-dependencies — the
/// NEW owner rule, "no ticket can be made without essential config"): the
/// guard refuses with the unified actionable 422 while essential config
/// (`project_dir`) is unset — BEFORE `create_brief`. Brief creation also
/// spawns the ticket's LIFETIME owning agent + the BRIEF roster
/// (align-agent-lifecycle D1/D2) — gated by `live_spawn`, fail-soft by
/// contract (a spawn failure is audited on the ticket, never fails this
/// request; the fail-soft spawn is UNCHANGED by the prerequisite gate —
/// live_spawn owns readiness).
pub async fn store(Valid(input): Valid<NewTicket>) -> laravel::Result<Created<Value>> {
    let actor = authenticated_actor()?;
    SettingsService::new()
        .ensure_config_prerequisites(SettingKey::ESSENTIAL, |_| {
            "you must set the project directory before tickets can be created".to_string()
        })
        .await?;
    let ticket = crate::application::pipeline::PipelineEngine::new()
        .create_brief(&input.title, &input.description, input.tags, actor)
        .await?;
    let _ = LiveSpawnService::new()
        .try_spawn_for_brief(&ticket.reference, actor)
        .await;
    Ok(Created(json!({ "ticket": ticket_json(&ticket) })))
}

/// `PATCH /api/tickets/{reference}` — content update (title/description/
/// tags); refused on Done (409) and inactive (422) tickets.
pub async fn update(
    Params(reference): Params<String>,
    Valid(input): Valid<UpdateTicket>,
) -> laravel::Result<Json<Value>> {
    let content = TicketContentUpdate {
        title: input.title,
        description: input.description,
        tags: input.tags,
    };
    let ticket = TicketService::new().update(&reference, content).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `DELETE /api/tickets/{reference}` — the CONFIRMED soft delete (ticket-
/// lifecycle R4): the endpoint takes the confirmed action; the UI confirm
/// popup (Phase F) is client-side — dismissing it never calls this endpoint
/// (no call, no event). Sets status `inactive` + logs the event; never
/// hard-deletes. Idempotent on an already-inactive ticket; 409 on Done.
pub async fn destroy(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = TicketService::new().soft_delete(&reference, actor).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/restore` — returns an inactive ticket to
/// active (409 unless inactive; logged as a restore event).
pub async fn restore(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = TicketService::new().restore(&reference, actor).await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/review-prompt` — the review-link channel
/// (board-ui R4/F8): a central prompt to the owning Kanbyte agent to review
/// and edit the ticket; the submitted text is logged as an event. Phase
/// E-1b: after the event is recorded, the message is ALSO delivered to the
/// owning agent's OpenCode session when there is one to deliver to
/// (best-effort, fail-soft — [`deliver_to_owning_agent`]; the event log
/// remains the parity source of truth).
pub async fn review_prompt(
    Params(reference): Params<String>,
    Valid(input): Valid<ReviewPrompt>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = TicketService::new()
        .review_prompt(&reference, &input.message, actor)
        .await?;
    crate::application::delivery::deliver_to_owning_agent(&reference, &input.message).await;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/update-prompt` — the Update control's
/// parity endpoint (board-ui R3/F3; adjudicated E2-FLAG-1): a prompt to the
/// agent executing this ticket (Tasks/Review/Test cards). Distinct from the
/// review-prompt channel (R4 — review/edit request): the event carries the
/// update-specific detail. After the event is recorded, the message is ALSO
/// delivered to the owning agent's OpenCode session when there is one to
/// deliver to (best-effort, fail-soft — [`deliver_to_owning_agent`]; the
/// event log remains the parity source of truth). 409 on Done, 422 on
/// inactive tickets and on an empty message.
pub async fn update_prompt(
    Params(reference): Params<String>,
    Valid(input): Valid<UpdatePrompt>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = TicketService::new()
        .update_prompt(&reference, &input.message, actor)
        .await?;
    crate::application::delivery::deliver_to_owning_agent(&reference, &input.message).await;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/assign-agent` — the Assign control's parity
/// endpoint (add-agent-registry D3; board-ui): sets or clears the ticket's
/// assigned agent. Body `{agent}` — a registry name, or empty/absent to
/// unassign. 404 unknown ticket/agent, 409 Done; the `agent_assigned` event
/// (`{agent, previous}`) rides the ticket's History. No live delivery — the
/// assignment takes effect at the NEXT Go (the pin chain reads it there).
pub async fn assign_agent(
    Params(reference): Params<String>,
    Valid(input): Valid<AssignAgent>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let ticket = TicketService::new()
        .assign_agent(&reference, input.agent, actor)
        .await?;
    Ok(Json(json!({ "ticket": ticket_json(&ticket) })))
}

/// `POST /api/tickets/{reference}/reconnect-session` — the launch menu's
/// Reconnect parity endpoint (add-session-recovery D2/D3): restores the
/// binding of the run's still-available OpenCode session — its herdr tab
/// (re)opens in the ticket's workspace and attaches to the run; NO new prompt,
/// NO new session. Body `{run_id?}` (absent ⇒ the ticket's owning run).
/// 404 unknown ticket/run or a run that belongs to another ticket; 409 Done
/// (terminal), inactive (422), a run without a session, or an UNAVAILABLE
/// session (the UI then offers restart); idempotent on an already-bound run
/// (no duplicate tab, no duplicate event). The `session_recovered` event
/// (`{action: "reconnected"}`) rides the ticket's History.
pub async fn reconnect_session(
    Params(reference): Params<String>,
    Valid(input): Valid<RecoverSession>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    // The adapters resolve per use (task 3.3 pattern): the driver's endpoint
    // from the settings (the model is irrelevant — reconnect creates no
    // session), the herdr port from its resolved bin.
    let settings = SettingsService::new();
    let mut driver = OpenCodeAdapter::from_resolved(settings.opencode_api_url().await?, None);
    let mut herdr = RealHerdr::new(settings.herdr_bin().await?);
    let run = SessionRecoveryService::new()
        .reconnect_with(&mut driver, &mut herdr, &reference, input.run_id, actor)
        .await?;
    Ok(Json(json!({ "run": run_summary_json(&run) })))
}

/// `POST /api/tickets/{reference}/restart-session` — the launch menu's
/// Start-new-session parity endpoint (add-session-recovery D2/D4): a fresh
/// OpenCode session on the chosen model (body `{model}` — the registry's
/// `providerID/modelID` rule, 422 on a malformed shape) or the pin chain
/// (absent), re-paired to the ticket as a NEW run record carrying the ticket
/// history (the supervisor's regeneration pattern) + its herdr tab. Body
/// `{run_id?, model?}`. 404 unknown ticket/run or a foreign run; 409 Done
/// (terminal); 422 inactive or malformed model. Fail-soft on herdr (the
/// re-pairing stands). The `session_recovered` event (`{action: "restarted"}`,
/// `model` when chosen) rides the ticket's History; the old run record stays.
pub async fn restart_session(
    Params(reference): Params<String>,
    Valid(input): Valid<RestartSession>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    // D2 — the malformed-model 422 is input validation at the HTTP boundary
    // (the service doc pins the split): the registry's pin rule is the ONE
    // rule. Absent, the pin chain resolves (the ticket's current stage's
    // selected model → assigned agent → default assigned agent → global →
    // server default — add-agent-registry D3 + F2-A).
    let model = match input.model {
        Some(model) => {
            agent_registry::validate_model(&model)?;
            Some(model)
        }
        // The stage threads through EVERY resolution site (the
        // agent-integration MODIFIED requirement): the restarted session
        // belongs to the ticket's CURRENT stage, so the chain's stage-model
        // tier resolves against it. A missing ticket reads no stage tier —
        // the service's 404 stands, the chain falls through unchanged.
        None => {
            let stage = TicketRepository
                .find_by_reference(&reference)
                .await?
                .map(|ticket| ticket.stage);
            LiveSpawnService::new().resolve_model_pin(&reference, stage).await?
        }
    };
    let settings = SettingsService::new();
    let mut driver = OpenCodeAdapter::from_resolved(settings.opencode_api_url().await?, model.clone());
    let mut herdr = RealHerdr::new(settings.herdr_bin().await?);
    let run = SessionRecoveryService::new()
        .restart_with(
            &mut driver,
            &mut herdr,
            &reference,
            input.run_id,
            model.as_deref(),
            actor,
        )
        .await?;
    Ok(Json(json!({ "run": run_summary_json(&run) })))
}
