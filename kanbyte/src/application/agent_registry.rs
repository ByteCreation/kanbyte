//! Agent registry service (add-agent-registry D1/D2/D3): the CRUD surface
//! over the registry port with its validation rules and the
//! `agent_registry_changed` audit emission.
//!
//! One state, two doors (design decision 9): the settings page's Agents group
//! and the parity endpoints (`GET`/`POST /api/agents`,
//! `PATCH`/`DELETE /api/agents/{name}`) drive the SAME service, and every
//! mutation appends ONE ticketless `agent_registry_changed` event
//! (`{action, name, fields}`) with the request's actor channel — the registry
//! is configuration, like `config_changed`, not ticket state (D2).
//!
//! Validation (task 3.1): the name is unique (the store's rule — a duplicate
//! refuses with 422), the model pin is a `providerID/modelID` string (the same
//! shape the global `opencode_model` key uses), and the icon is a non-empty
//! glyph key or image URL. On PATCH, the optional pin/icon follow the
//! framework's merge-update pattern: a field the request leaves out keeps its
//! stored value, an explicit null/blank clears it, a value replaces it — so a
//! pin can be removed without a dedicated endpoint.
//!
//! The service holds the CONCRETE sqlite repository (the house pattern —
//! [`SettingsService`](super::settings) / [`TokenService`](super::tokens));
//! the domain trait remains the contract, exercised by the adapter's
//! integration tests (tests/agent_registry.rs).

use laravel::validation::Sometimes;
use serde_json::{Value, json};

use crate::application::event_log::{EventLogService, NO_TICKET_REFERENCE};
use crate::domain::{Actor, AgentRegistryEntry, AgentRepository, AgentRepositoryError, EventKind};
use crate::infra::sqlite::agent_registry::SqliteAgentRepository;

/// Input for [`AgentRegistryService::create`]: the fields the caller
/// supplies. `model`/`icon` are optional (an empty string clears to unset);
/// `enabled` defaults to true — a new agent joins the pool.
#[derive(Clone, Debug, Default)]
pub struct NewAgent {
    pub name: String,
    pub role: String,
    pub model: Option<String>,
    pub icon: Option<String>,
    pub enabled: Option<bool>,
}

/// Input for [`AgentRegistryService::update`]: the three states a PATCH field
/// can carry — the framework's documented JSON merge-update pattern
/// (validation.md "Fields a request may leave out"): `Missing` keeps the
/// stored value, `Present(None)` (an explicit null or blank) clears it, and
/// `Present(Some(value))` replaces it (validated). `role` is a
/// `Sometimes<String>` — the framework turns a blank into `Missing`, so the
/// role can be set or kept, never cleared (a required, non-empty label).
#[derive(Clone, Debug, Default)]
pub struct AgentUpdate {
    pub role: Sometimes<String>,
    pub model: Sometimes<Option<String>>,
    pub icon: Sometimes<Option<String>>,
    pub enabled: Sometimes<bool>,
}

/// The agent registry service: CRUD + validation + the `agent_registry_changed`
/// audit over the sqlite registry.
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentRegistryService {
    agents: SqliteAgentRepository,
    events: EventLogService,
}

impl AgentRegistryService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every registry entry, in name order (the settings Agents group renders
    /// disabled rows too).
    pub async fn list(&self) -> laravel::Result<Vec<AgentRegistryEntry>> {
        self.agents.list().await.map_err(store_failure)
    }

    /// The available-agents pool: the ENABLED entries, in name order — the
    /// board's Assign dropdown, the `agent.default_assigned` validation pool,
    /// and the Go-time pin lookup (D3).
    pub async fn pool(&self) -> laravel::Result<Vec<AgentRegistryEntry>> {
        self.agents.list_enabled().await.map_err(store_failure)
    }

    /// One entry by name, or 404 (the HTTP layer's mapping of the store's
    /// `None`).
    pub async fn get(&self, name: &str) -> laravel::Result<AgentRegistryEntry> {
        self.agents
            .get(name)
            .await
            .map_err(store_failure)?
            .ok_or_else(|| laravel::abort_with(404, format!("agent {name} is not registered")))
    }

    /// Registers a new agent (the POST /api/agents path): validated, created,
    /// and audited (`action: created`, the full field set). A duplicate name
    /// refuses with 422 (the unique-name rule, D2 — no event).
    pub async fn create(&self, input: NewAgent, actor: Actor) -> laravel::Result<AgentRegistryEntry> {
        validate_name(&input.name)?;
        validate_role(&input.role)?;
        let model = normalize_optional(input.model);
        if let Some(pin) = &model {
            validate_model(pin)?;
        }
        let icon = normalize_optional(input.icon);
        if let Some(icon) = &icon {
            validate_icon(icon)?;
        }

        let entry = AgentRegistryEntry {
            name: input.name.trim().to_string(),
            role: input.role.trim().to_string(),
            model,
            icon,
            enabled: input.enabled.unwrap_or(true),
        };
        let created = self.agents.create(&entry).await.map_err(|error| match error {
            AgentRepositoryError::DuplicateName(name) => laravel::abort_with(
                422,
                format!("an agent named {name} is already registered — names are unique"),
            ),
            other => store_failure(other),
        })?;
        self.record_change("created", &created.name, &entry_fields(&created), actor)
            .await?;
        Ok(created)
    }

    /// Updates an entry (the PATCH /api/agents/{name} path): merged over the
    /// stored row (`None` fields keep), validated, written, and audited
    /// (`action: updated`, the CHANGED fields only). 404 on an unknown name —
    /// no event (the spec's delete-refusal rule covers the whole family).
    pub async fn update(&self, name: &str, input: AgentUpdate, actor: Actor) -> laravel::Result<AgentRegistryEntry> {
        let current = self.get(name).await?;

        // role: Present = set (validated); Missing = keep. A `Sometimes<String>`
        // never presents a blank — the framework turns one into `Missing` — so
        // the role is set or kept, never cleared.
        let role = match input.role {
            Sometimes::Present(role) => {
                validate_role(&role)?;
                role.trim().to_string()
            }
            Sometimes::Missing => current.role.clone(),
        };
        // model/icon: Present(None) = clear; Present(Some(value)) = set
        // (validated); Missing = keep.
        let model = match input.model {
            Sometimes::Present(model) => {
                if let Some(pin) = &model {
                    validate_model(pin)?;
                }
                model
            }
            Sometimes::Missing => current.model.clone(),
        };
        let icon = match input.icon {
            Sometimes::Present(icon) => {
                if let Some(icon) = &icon {
                    validate_icon(icon)?;
                }
                icon
            }
            Sometimes::Missing => current.icon.clone(),
        };
        let enabled = match input.enabled {
            Sometimes::Present(enabled) => enabled,
            Sometimes::Missing => current.enabled,
        };

        let merged = AgentRegistryEntry {
            name: current.name.clone(),
            role,
            model,
            icon,
            enabled,
        };

        let updated = self
            .agents
            .update(name, &merged)
            .await
            .map_err(store_failure)?
            .expect("the entry exists — `get` above refused an unknown name");
        self.record_change("updated", name, &changed_fields(&current, &updated), actor)
            .await?;
        Ok(updated)
    }

    /// Removes an entry (the DELETE /api/agents/{name} path): 404 on an
    /// unknown name with NO event (the spec's refusal rule); on success the
    /// row is hard-removed (the registry is configuration, not ticket state)
    /// and audited (`action: removed`, the removed entry's fields). An
    /// assignment naming a removed agent degrades to the documented fallback
    /// (D3 — `tickets.assigned_agent` carries no FK).
    pub async fn remove(&self, name: &str, actor: Actor) -> laravel::Result<AgentRegistryEntry> {
        let removed = self.get(name).await?;
        self.agents.remove(name).await.map_err(store_failure)?;
        self.record_change("removed", name, &entry_fields(&removed), actor)
            .await?;
        Ok(removed)
    }

    /// D2 — the audit emission: one ticketless `agent_registry_changed` event
    /// per mutation, carrying `{action, name, fields}` with the request's
    /// actor channel.
    async fn record_change(&self, action: &str, name: &str, fields: &Value, actor: Actor) -> laravel::Result<()> {
        let detail = json!({
            "action": action,
            "name": name,
            "fields": fields,
        });
        self.events
            .record(
                NO_TICKET_REFERENCE,
                EventKind::AgentRegistryChanged,
                actor,
                detail.to_string(),
            )
            .await?;
        Ok(())
    }
}

/// The entry's full field set — the `fields` payload of a `created`/`removed`
/// audit (the removed entry's fields are the only record of what went away).
fn entry_fields(entry: &AgentRegistryEntry) -> Value {
    json!({
        "role": entry.role,
        "model": entry.model,
        "icon": entry.icon,
        "enabled": entry.enabled,
    })
}

/// The CHANGED fields only — the `fields` payload of an `updated` audit (new
/// values; an unchanged field is not noise).
fn changed_fields(old: &AgentRegistryEntry, new: &AgentRegistryEntry) -> Value {
    let mut fields = serde_json::Map::new();
    if old.role != new.role {
        fields.insert("role".to_string(), json!(new.role));
    }
    if old.model != new.model {
        fields.insert("model".to_string(), json!(new.model));
    }
    if old.icon != new.icon {
        fields.insert("icon".to_string(), json!(new.icon));
    }
    if old.enabled != new.enabled {
        fields.insert("enabled".to_string(), json!(new.enabled));
    }
    Value::Object(fields)
}

/// The empty-clears convention (the CREATE path): an empty/whitespace string
/// clears to `None` (the stored value is unset); `None` stays `None`. On the
/// PATCH path the framework's `Sometimes` carries the same three states
/// (missing keeps, null/blank clears, value sets) — see [`AgentUpdate`].
fn normalize_optional(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn validate_name(name: &str) -> laravel::Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) || trimmed.chars().count() > 64 {
        return Err(laravel::abort_with(
            422,
            "invalid agent name: expected a non-empty name without whitespace (max 64 chars)".to_string(),
        ));
    }
    Ok(())
}

fn validate_role(role: &str) -> laravel::Result<()> {
    if role.trim().is_empty() {
        return Err(laravel::abort_with(
            422,
            "invalid agent role: expected a non-empty label".to_string(),
        ));
    }
    Ok(())
}

/// The registry's model-pin rule — `providerID/modelID` shape (422 otherwise).
/// The ONE pin rule: registry writes validate through it (add-agent-registry
/// D2) and the session-restart endpoint validates its body's model choice
/// through the same function (add-session-recovery D2 — the pin chain's model
/// shape is the registry's, not a second vocabulary).
pub fn validate_model(model: &str) -> laravel::Result<()> {
    let trimmed = model.trim();
    if trimmed.is_empty() || !trimmed.contains('/') {
        return Err(laravel::abort_with(
            422,
            "invalid agent model: expected a non-empty providerID/modelID string".to_string(),
        ));
    }
    Ok(())
}

fn validate_icon(icon: &str) -> laravel::Result<()> {
    let trimmed = icon.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) || trimmed.chars().count() > 255 {
        return Err(laravel::abort_with(
            422,
            "invalid agent icon: expected a non-empty glyph key or image URL without whitespace (max 255 chars)"
                .to_string(),
        ));
    }
    Ok(())
}

fn store_failure(error: AgentRepositoryError) -> laravel::Error {
    laravel::abort_with(500, error.to_string())
}
