//! Agent registry handlers (add-agent-registry D1; api-parity R4): the parity
//! surface over the [`AgentRegistryService`] — the SAME door for the settings
//! Agents group and agents (decision 9: no human-only path).
//!
//! - `GET /api/agents` — every entry, name order (disabled included — the
//!   settings Agents group renders them too).
//! - `POST /api/agents` — body `{name, role, model?, icon?, enabled?}`; 422
//!   invalid (duplicate name / bad field shape); 201 on success.
//! - `PATCH /api/agents/{name}` — merge-update (the framework's `Sometimes`
//!   three states: a left-out field keeps its stored value, an explicit
//!   null/blank clears it, a value replaces it); 404 unknown, 422 invalid.
//! - `DELETE /api/agents/{name}` — removes the entry; 404 unknown (NO event on
//!   refusal). An assignment naming a removed agent degrades to the documented
//!   fallback (no FK, D3).
//!
//! The actor comes from the request's authenticated channel, so every mutation
//! is audited with the request's channel (`agent_registry_changed`, D2).

use laravel::http::Created;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::{Value, json};

use crate::application::agent_registry::{AgentRegistryService, AgentUpdate, NewAgent};
use crate::http::handlers::serializers::agent_json;
use crate::http::middleware::authenticated_actor;

/// `POST /api/agents` input (add-agent-registry D2): the new entry. `name` and
/// `role` are required; `model`/`icon` are optional (an empty string clears to
/// unset); `enabled` is optional and defaults to true — a new agent joins the
/// available-agents pool.
#[laravel::input]
#[validate(anyone)]
pub struct NewAgentInput {
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub role: String,
    pub model: Option<String>,
    pub icon: Option<String>,
    pub enabled: Option<bool>,
}

/// `PATCH /api/agents/{name}` input: the framework's merge-update pattern
/// (validation.md "Fields a request may leave out") — a field the request
/// leaves out (`Missing`) keeps its stored value, an explicit null/blank
/// (`Present(None)`) clears it, a value (`Present(Some(_))`) replaces it.
/// `role` is `Sometimes<String>`: the framework turns a blank into `Missing`,
/// so the role is set or kept, never cleared.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateAgentInput {
    pub role: Sometimes<String>,
    pub model: Sometimes<Option<String>>,
    pub icon: Sometimes<Option<String>>,
    pub enabled: Sometimes<bool>,
}

/// `GET /api/agents` — every registry entry, name order (the available-agents
/// pool is the enabled subset; the settings group lists all of them).
pub async fn index() -> laravel::Result<Json<Value>> {
    let agents = AgentRegistryService::new().list().await?;
    Ok(Json(json!({
        "agents": agents.iter().map(agent_json).collect::<Vec<_>>(),
    })))
}

/// `POST /api/agents` — registers a new entry; 422 on a duplicate name or an
/// invalid field; audited (`agent_registry_changed`, action `created`).
pub async fn store(Valid(input): Valid<NewAgentInput>) -> laravel::Result<Created<Value>> {
    let actor = authenticated_actor()?;
    let entry = AgentRegistryService::new()
        .create(
            NewAgent {
                name: input.name,
                role: input.role,
                model: input.model,
                icon: input.icon,
                enabled: input.enabled,
            },
            actor,
        )
        .await?;
    Ok(Created(json!({ "agent": agent_json(&entry) })))
}

/// `PATCH /api/agents/{name}` — merge-update over the stored row; 404 unknown
/// name (no event), 422 invalid; audited (`action: updated`, changed fields).
pub async fn update(
    Params(name): Params<String>,
    Valid(input): Valid<UpdateAgentInput>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let entry = AgentRegistryService::new()
        .update(
            &name,
            AgentUpdate {
                role: input.role,
                model: input.model,
                icon: input.icon,
                enabled: input.enabled,
            },
            actor,
        )
        .await?;
    Ok(Json(json!({ "agent": agent_json(&entry) })))
}

/// `DELETE /api/agents/{name}` — removes the entry (hard delete — the registry
/// is configuration, not ticket state); 404 unknown with NO event (the spec's
/// refusal rule); audited (`action: removed`) on success. An assignment naming
/// the removed agent degrades to the documented fallback (no FK, D3).
pub async fn destroy(Params(name): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let entry = AgentRegistryService::new().remove(&name, actor).await?;
    Ok(Json(json!({ "agent": agent_json(&entry) })))
}
