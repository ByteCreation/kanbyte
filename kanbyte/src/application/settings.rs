//! Settings service (add-settings-page D1–D5, D9): the resolution order, the
//! per-key validation dispatch, and the `config_changed` audit emission.
//!
//! One state, two doors (design decision 9): the settings page and the parity
//! API (`GET/PUT/DELETE /api/settings`) resolve and write through THIS service,
//! and every consumer reads settings per use through it (task 3.3) — the db
//! override tier is consulted on every read, so an override takes effect on
//! the next use without a restart (D4).
//!
//! Resolution (D1): **db override → env value → built-in default**. The env
//! tier is the framework's config layer (`src/config/services.rs` sections —
//! process env + `.env` + test overrides); a key with no env tier (theme — D3)
//! or no override and no env value resolves to its built-in default (or stays
//! unset). Secrets (D5) are refused structurally: a secret key is never read
//! into the store, never served (the GET response carries no value), and
//! PUT/DELETE on it is a 404 — the key is not configurable, period.
//!
//! Audit (D9): every set/clear appends a ticketless `config_changed` event
//! carrying `{key, old_value, new_value, old_source, new_source}` with the
//! request's actor channel — the event log is the settings history; the store
//! itself is current-state only.

use std::time::Duration;

use serde_json::{Value, json};

use crate::application::event_log::{EventLogService, NO_TICKET_REFERENCE};
use crate::config::services::{Herdr, Kanbyte, OpenCode};
use crate::domain::{
    Actor, AgentRepository, EventKind, ResolvedSetting, SettingKey, SettingSource, SettingValueType,
    SettingsRepository, SettingsStoreError,
};
use crate::infra::sqlite::agent_registry::SqliteAgentRepository;
use crate::infra::sqlite::settings::SqliteSettingsRepository;

/// The settings service: resolution + validation + audit over the sqlite
/// override store. Concrete repository dependency (the TokenService/
/// EventLogService precedent — application → infra concrete types are the
/// house pattern; the domain trait remains the contract, exercised by the
/// adapter's integration tests). The agent repository joins for the one key
/// whose validation needs the registry pool (`agent.default_assigned`,
/// add-agent-registry D3).
#[derive(Clone, Copy, Debug, Default)]
pub struct SettingsService {
    settings: SqliteSettingsRepository,
    agents: SqliteAgentRepository,
    events: EventLogService,
}

impl SettingsService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every registry item, resolved (the GET /api/settings response and the
    /// settings page — one assembly, two doors).
    pub async fn all(&self) -> laravel::Result<Vec<ResolvedSetting>> {
        let mut resolved = Vec::new();
        for key in SettingKey::ALL {
            resolved.push(self.resolve(key).await?);
        }
        Ok(resolved)
    }

    /// Resolve one key: db override → env → built-in default (D1), read per
    /// use (D4 — no boot caching). A secret key is never read (D5): it
    /// resolves valueless from the env tier, which is where it lives.
    pub async fn resolve(&self, key: SettingKey) -> laravel::Result<ResolvedSetting> {
        if key.is_secret() {
            return Ok(ResolvedSetting {
                key,
                value: None,
                source: SettingSource::Env,
            });
        }
        if let Some(value) = self.settings.get_override(key.as_str()).await.map_err(store_failure)? {
            return Ok(ResolvedSetting {
                key,
                value: Some(value),
                source: SettingSource::Db,
            });
        }
        if let Some(value) = env_value(key) {
            return Ok(ResolvedSetting {
                key,
                value: Some(value),
                source: SettingSource::Env,
            });
        }
        Ok(ResolvedSetting {
            key,
            value: key.default_value().map(str::to_string),
            source: SettingSource::Default,
        })
    }

    /// Set an override (the PUT /api/settings/{key} path): secret keys refused
    /// structurally (D5 — 404), the value validated against the registry (422
    /// with the key's rules as the reason), the override upserted, and
    /// `config_changed` emitted (D9). Returns the resolved state after the
    /// write.
    pub async fn set(&self, key: SettingKey, value: &str, actor: Actor) -> laravel::Result<ResolvedSetting> {
        refuse_secret(key)?;
        let value = value.trim();
        key.validate(value).map_err(|reason| {
            laravel::abort_with(422, format!("invalid value for setting {}: {reason}", key.as_str()))
        })?;
        // add-agent-registry D3: the default-assigned choice is validated
        // against the ENABLED pool on save (the domain's validate covers the
        // name shape; membership needs the registry — 422 with the pool as the
        // reason).
        if key == SettingKey::AgentDefaultAssigned {
            let pool = self
                .agents
                .list_enabled()
                .await
                .map_err(|error| laravel::abort_with(500, error.to_string()))?;
            if !pool.iter().any(|entry| entry.name == value) {
                return Err(laravel::abort_with(
                    422,
                    format!(
                        "invalid value for setting {}: {} is not an enabled agent",
                        key.as_str(),
                        value
                    ),
                ));
            }
        }

        let old = self.resolve(key).await?;
        self.settings
            .set_override(key.as_str(), value, actor.as_str())
            .await
            .map_err(store_failure)?;
        let new = self.resolve(key).await?;
        self.record_config_change(key, &old, &new, actor).await?;
        Ok(new)
    }

    /// Clear an override (the DELETE /api/settings/{key} path): the resolution
    /// falls back to env/default (D1), and `config_changed` records the
    /// transition. Clearing a key with no override is a no-op write that still
    /// audits (the old and new states are identical) — the event log stays the
    /// complete settings history.
    pub async fn clear(&self, key: SettingKey, actor: Actor) -> laravel::Result<ResolvedSetting> {
        refuse_secret(key)?;

        let old = self.resolve(key).await?;
        self.settings
            .clear_override(key.as_str())
            .await
            .map_err(store_failure)?;
        let new = self.resolve(key).await?;
        self.record_config_change(key, &old, &new, actor).await?;
        Ok(new)
    }

    // --- Typed consumer accessors (task 3.3) ------------------------------
    //
    // Every consumer reads through these, per use: a db override takes effect
    // on the next call without a restart (D4). A value that somehow fails to
    // parse (garbage written straight into the db) falls back to the config
    // tier with a warning — never a panic, never a silent wrong value.

    /// The live-spawn cost gate (read on Go — add-live-agent-spawn L5).
    pub async fn live_spawn(&self) -> laravel::Result<bool> {
        self.boolean(SettingKey::LiveSpawn).await
    }

    /// Whether roster reviewers may run on high thinking (read at roster
    /// spawn — agent-integration R2).
    pub async fn high_thinking(&self) -> laravel::Result<bool> {
        self.boolean(SettingKey::HighThinking).await
    }

    /// The model freshly spawned sessions run on (read at spawn); `None` ⇒
    /// the OpenCode server's own default.
    pub async fn opencode_model(&self) -> laravel::Result<Option<String>> {
        Ok(self.resolve(SettingKey::OpencodeModel).await?.value)
    }

    /// The OpenCode server base URL (read per call).
    pub async fn opencode_api_url(&self) -> laravel::Result<String> {
        self.text(SettingKey::OpencodeApiUrl).await
    }

    /// Path to the herdr binary (read per invocation).
    pub async fn herdr_bin(&self) -> laravel::Result<String> {
        self.text(SettingKey::HerdrBin).await
    }

    /// Silence threshold for the stall sweep (read per sweep).
    pub async fn heartbeat_timeout(&self) -> laravel::Result<Duration> {
        self.seconds(SettingKey::HeartbeatTimeoutSeconds).await
    }

    /// Recovery grace for a stalled run (read per sweep).
    pub async fn stall_timeout(&self) -> laravel::Result<Duration> {
        self.seconds(SettingKey::StallTimeoutSeconds).await
    }

    /// The API base embedded in the connection header (read at spawn).
    pub async fn kanbyte_api_base(&self) -> laravel::Result<String> {
        self.text(SettingKey::KanbyteApiBase).await
    }

    /// The theme override: `Some("light")` / `Some("dark")`, or `None` =
    /// follow the OS (D3). The head script renders this server-side; the
    /// client never stores it.
    pub async fn theme(&self) -> laravel::Result<Option<String>> {
        Ok(self.resolve(SettingKey::Theme).await?.value)
    }

    /// The default assigned agent (add-agent-registry D3, read at spawn): the
    /// registry name the pin chain consults for unassigned tickets, or `None`
    /// (unset ⇒ the chain falls through to the global `opencode_model`). A
    /// stored name whose agent was removed later reads as-is — the pin chain's
    /// registry lookup degrades to the next tier (no FK, D3).
    pub async fn agent_default_assigned(&self) -> laravel::Result<Option<String>> {
        Ok(self.resolve(SettingKey::AgentDefaultAssigned).await?.value)
    }

    async fn boolean(&self, key: SettingKey) -> laravel::Result<bool> {
        let resolved = self.resolve(key).await?;
        match resolved.value.as_deref() {
            Some(value) => Ok(value.trim().eq_ignore_ascii_case("true")),
            None => {
                tracing::warn!(
                    key = key.as_str(),
                    "boolean setting resolved to no value — defaulting to false"
                );
                Ok(false)
            }
        }
    }

    async fn text(&self, key: SettingKey) -> laravel::Result<String> {
        let resolved = self.resolve(key).await?;
        Ok(resolved
            .value
            .unwrap_or_else(|| key.default_value().unwrap_or_default().to_string()))
    }

    async fn seconds(&self, key: SettingKey) -> laravel::Result<Duration> {
        let resolved = self.resolve(key).await?;
        let parsed = resolved
            .value
            .as_deref()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .filter(|seconds| *seconds > 0);
        match parsed {
            Some(seconds) => Ok(Duration::from_secs(seconds)),
            None => {
                tracing::warn!(
                    key = key.as_str(),
                    "timeout setting resolved to an unparseable value — falling back to the config tier"
                );
                Ok(config_timeout(key))
            }
        }
    }

    /// D9 — the audit emission: one ticketless `config_changed` event per
    /// set/clear, carrying the old/new values and sources.
    async fn record_config_change(
        &self,
        key: SettingKey,
        old: &ResolvedSetting,
        new: &ResolvedSetting,
        actor: Actor,
    ) -> laravel::Result<()> {
        let detail = json!({
            "key": key.as_str(),
            "old_value": setting_value_json(key, old.value.as_deref()),
            "new_value": setting_value_json(key, new.value.as_deref()),
            "old_source": old.source.as_str(),
            "new_source": new.source.as_str(),
        });
        self.events
            .record(NO_TICKET_REFERENCE, EventKind::ConfigChanged, actor, detail.to_string())
            .await?;
        Ok(())
    }
}

/// The wire form of a setting's effective value, typed by the key's value
/// shape (D2): booleans as JSON booleans, seconds as JSON numbers, the rest
/// as strings; `None` (unset / secret) as JSON null. Shared by the event
/// detail (D9) and the response serializers.
pub fn setting_value_json(key: SettingKey, value: Option<&str>) -> Value {
    match (key.value_type(), value) {
        (SettingValueType::Boolean, Some(value)) => Value::Bool(value.trim().eq_ignore_ascii_case("true")),
        (SettingValueType::Integer, Some(value)) => value
            .trim()
            .parse::<i64>()
            .map(Value::from)
            .unwrap_or(Value::String(value.to_string())),
        (_, Some(value)) => Value::String(value.to_string()),
        (_, None) => Value::Null,
    }
}

/// D5 — secret keys are not configurable, period: PUT/DELETE on one is a 404
/// (not a 422 — the key does not exist as a configurable setting), and no
/// value is stored or logged.
fn refuse_secret(key: SettingKey) -> laravel::Result<()> {
    if key.is_secret() {
        return Err(laravel::abort_with(
            404,
            format!("setting {} is not configurable — secrets are env-only", key.as_str()),
        ));
    }
    Ok(())
}

/// The env tier (D1): the framework's config layer for the key — the same
/// sections the consumers read before this change, now one tier of a per-use
/// resolution. `None` = the key has no env tier: theme (D3 — unset = follow
/// the OS), the secret (D5 — never read), and the default assigned agent
/// (add-agent-registry — db/default tiers only; the pool lives in the registry).
fn env_value(key: SettingKey) -> Option<String> {
    let config = laravel::config();
    match key {
        SettingKey::Theme | SettingKey::OpencodePassword | SettingKey::AgentDefaultAssigned => None,
        SettingKey::LiveSpawn => Some(config.section::<Kanbyte>().live_spawn.to_string()),
        SettingKey::HighThinking => Some(config.section::<Kanbyte>().high_thinking_available.to_string()),
        SettingKey::HeartbeatTimeoutSeconds => {
            Some(config.section::<Kanbyte>().heartbeat_timeout.as_secs().to_string())
        }
        SettingKey::StallTimeoutSeconds => Some(config.section::<Kanbyte>().stall_timeout.as_secs().to_string()),
        SettingKey::KanbyteApiBase => Some(config.section::<Kanbyte>().api_base_url.clone()),
        SettingKey::OpencodeModel => config.section::<OpenCode>().model.clone(),
        SettingKey::OpencodeApiUrl => Some(config.section::<OpenCode>().api_url.clone()),
        SettingKey::HerdrBin => Some(config.section::<Herdr>().bin.clone()),
    }
}

/// The config-tier fallback for a timeout whose resolved value somehow failed
/// to parse (garbage written straight into the db) — the sweep still runs on a
/// sane threshold, with a warning.
fn config_timeout(key: SettingKey) -> Duration {
    let config = laravel::config();
    match key {
        // ExactDuration derefs to std Duration (clippy: no `.into()` needed).
        SettingKey::StallTimeoutSeconds => *config.section::<Kanbyte>().stall_timeout,
        _ => *config.section::<Kanbyte>().heartbeat_timeout,
    }
}

fn store_failure(error: SettingsStoreError) -> laravel::Error {
    laravel::abort_with(500, error.to_string())
}
