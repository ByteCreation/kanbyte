//! Settings service (add-settings-page D1–D5, D9; reworked FILE-DRIVEN by
//! add-file-driven-config D1–D4): the resolution order, the per-key validation
//! dispatch, the one-shot first-load migration, and the `config_changed` audit
//! emission.
//!
//! One state, two doors (design decision 9): the settings page and the parity
//! API (`GET/PUT/DELETE /api/settings`) resolve and write through THIS service,
//! and every consumer reads settings per use through it (task 3.3) — the
//! kanbyte.env file tier is consulted on every read (through the process-wide
//! conf cache), so a save takes effect on the next use without a restart (D4).
//!
//! Resolution (add-file-driven-config D4): **kanbyte.env → built-in default**
//! (two tiers). The db-override layer and the settings env tier are RETIRED —
//! the framework config sections stay for NON-settings config (OPENCODE_TIMEOUT_SECONDS,
//! KANBYTE_SEED_TOKEN) + infra. Secrets (D5) keep their env-only valueless
//! treatment: never read into the file, never served, PUT/DELETE ⇒ 404. The
//! one-shot first-load migration (D4) preserves the dev instance: at the first
//! load with NO kanbyte.env file, existing db overrides migrate into the file
//! AND the file is seeded from the ENV settings keys present in the process
//! environment (secrets excluded) — after it, neither tier is ever consulted.
//!
//! Audit (D9): every set/clear appends a ticketless `config_changed` event
//! carrying `{key, old_value, new_value, old_source, new_source}` with the
//! request's actor channel — the event log is the settings history; the file
//! itself is current-state only.

use std::collections::BTreeMap;
use std::time::Duration;

use laravel::errors::Status;
use serde_json::{Value, json};

use crate::application::event_log::{EventLogService, NO_TICKET_REFERENCE};
use crate::domain::{
    Actor, AgentRepository, EventKind, ResolvedSetting, SettingKey, SettingOverride, SettingSource, SettingValueType,
    SettingsRepository,
};
use crate::infra::{conf, sqlite::agent_registry::SqliteAgentRepository, sqlite::settings::SqliteSettingsRepository};

/// The unified config-prerequisite refusal (enforce-config-dependencies —
/// decision 1): the 422 every config-dependent door returns while a required
/// prerequisite is unset. The wire carries the actionable `message` (the
/// top-level shape `extractErrorMessage` reads) PLUS the structured
/// `prerequisite` body ({key, label, section} — the link's destination +
/// accessible name); the renderer (app.rs `with_errors`) serializes both.
#[derive(Debug, thiserror::Error, Status)]
#[status(422)]
#[error("{message}")]
pub struct ConfigPrerequisiteError {
    /// The unset prerequisite — its key/label/section ride the wire (the
    /// group name is the frontend link's slug source).
    pub prerequisite: SettingKey,
    /// The actionable message — names the prerequisite + the dependent
    /// action (the door's wording; the template names the prerequisite by
    /// its KEY — the prompts door's e2e toast pin requires 'project_dir').
    pub message: String,
}

/// The settings service: resolution + validation + audit over the kanbyte.env
/// file tier. Concrete repository dependencies (the TokenService/EventLogService
/// precedent — application → infra concrete types are the house pattern): the
/// conf module carries the file, the agent repository joins for the one key
/// whose validation needs the registry pool (`agent.default_assigned`,
/// add-agent-registry D3), and the settings store is read ONLY by the one-shot
/// first-load migration (the db tier retired — D4).
#[derive(Clone, Copy, Debug, Default)]
pub struct SettingsService {
    agents: SqliteAgentRepository,
    events: EventLogService,
    settings: SqliteSettingsRepository,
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

    /// Resolve one key: kanbyte.env → built-in default (add-file-driven-config
    /// D4), read per use through the process-wide conf cache (D3 — no
    /// per-request file read). A secret key is never read (D5): it resolves
    /// valueless from the env tier, which is where it lives. A blank file entry
    /// reads as unset (the lenient fall-through — an empty value is never a
    /// tier).
    pub async fn resolve(&self, key: SettingKey) -> laravel::Result<ResolvedSetting> {
        if key.is_secret() {
            return Ok(ResolvedSetting {
                key,
                value: None,
                source: SettingSource::Env,
            });
        }
        self.ensure_first_start().await?;
        if let Some(value) = conf::load()
            .values
            .get(key.as_str())
            .filter(|value| !value.trim().is_empty())
        {
            return Ok(ResolvedSetting {
                key,
                value: Some(value.clone()),
                source: SettingSource::File,
            });
        }
        Ok(ResolvedSetting {
            key,
            value: key.default_value().map(str::to_string),
            source: SettingSource::Default,
        })
    }

    /// The first-start gate (add-file-driven-config D4/D6): idempotent — when
    /// the kanbyte.env file is MISSING, the one-shot migration runs (db
    /// overrides + process-env settings keys → the file) and never runs again
    /// for this path/process. The redirect middleware calls it too, so the dev
    /// instance gets its file from the migration at the first web request and
    /// never sees the wizard.
    pub async fn ensure_first_start(&self) -> laravel::Result<()> {
        if conf::present() || !conf::claim_first_start() {
            return Ok(());
        }

        // (b) Seed from the ENV settings keys present in the process
        // environment (D4 — the dev instance's `.env` trio; secrets excluded).
        let mut entries = seed_entries_from_env(&|name| std::env::var(name).ok());

        // (a) The existing db overrides migrate ON TOP (db wins on conflict —
        // the dev instance's `theme=db:dark` lands as `theme = dark`). A store
        // failure warns and the env seeding stands (fail-soft — the migration
        // never bricks the boot).
        match self.settings.list_overrides().await {
            Ok(overrides) => entries.extend(seed_entries_from_db(&overrides)),
            Err(error) => tracing::warn!(
                "the first-load migration could not read the db overrides — seeding from the process env only: {error}"
            ),
        }

        // Nothing to migrate/seed: NO file (a fresh install → onboarding, D6).
        if entries.is_empty() {
            return Ok(());
        }
        conf::write_entries(&entries)
            .map_err(|error| laravel::abort_with(500, format!("kanbyte.env write failed: {error}")))?;
        tracing::info!(
            path = %conf::path().display(),
            keys = entries.len(),
            "kanbyte.env migrated/seeded at first load (the db + env tiers retire)"
        );
        Ok(())
    }

    /// Set a value (the PUT /api/settings/{key} path): secret keys refused
    /// structurally (D5 — 404), the value validated against the registry (422
    /// with the key's rules as the reason), written through to kanbyte.env
    /// (atomic + write-through, D3), and `config_changed` emitted (D9).
    /// Returns the resolved state after the write.
    pub async fn set(&self, key: SettingKey, value: &str, actor: Actor) -> laravel::Result<ResolvedSetting> {
        refuse_secret(key)?;
        let value = value.trim();
        key.validate(value).map_err(|reason| {
            laravel::abort_with(422, format!("invalid value for setting {}: {reason}", key.as_str()))
        })?;
        // enforce-config-dependencies (the universal guard — decision 1): the
        // item's declared prerequisites must be SET before it saves (today:
        // none — the declarative hook; a future key declares and inherits
        // enforcement automatically, no per-item wiring).
        self.ensure_config_prerequisites(key.prerequisites(), |prerequisite| {
            format!(
                "you must set {} before {} can be saved",
                prerequisite.as_str(),
                key.label()
            )
        })
        .await?;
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

        self.ensure_first_start().await?;
        let old = self.resolve(key).await?;
        conf::set(key.as_str(), value)
            .map_err(|error| laravel::abort_with(500, format!("kanbyte.env write failed: {error}")))?;
        let new = self.resolve(key).await?;
        self.record_config_change(key, &old, &new, actor).await?;
        Ok(new)
    }

    /// Clear a key's entry (the DELETE /api/settings/{key} path): the file
    /// entry is removed (the resolution falls to the built-in default — D4),
    /// and `config_changed` records the transition. Clearing a key with no
    /// entry is a no-op write that still audits (the old and new states are
    /// identical) — the event log stays the complete settings history.
    pub async fn clear(&self, key: SettingKey, actor: Actor) -> laravel::Result<ResolvedSetting> {
        refuse_secret(key)?;

        self.ensure_first_start().await?;
        let old = self.resolve(key).await?;
        conf::remove(key.as_str())
            .map_err(|error| laravel::abort_with(500, format!("kanbyte.env write failed: {error}")))?;
        let new = self.resolve(key).await?;
        self.record_config_change(key, &old, &new, actor).await?;
        Ok(new)
    }

    /// The shared config-prerequisite guard (enforce-config-dependencies —
    /// decision 1): resolves each required key; on the first UNSET
    /// prerequisite returns the unified actionable refusal — the 422 carrying
    /// the message + the structured `prerequisite` body. `message` builds the
    /// door's actionable message from the unset prerequisite: the template
    /// most doors use names it by its KEY ("you must set {prerequisite}
    /// before {dependent} can be saved" — the prompts door's e2e toast pin
    /// requires 'project_dir' in the message); doors with their own pinned
    /// wording (the ticket door — "you must set the project directory before
    /// tickets can be created") pass it verbatim. The guard is the ONE
    /// mechanism: `set()` calls it with the key's declared prerequisites;
    /// the prompts + ticket doors declare theirs at the endpoint.
    pub async fn ensure_config_prerequisites(
        &self,
        prerequisites: &[SettingKey],
        message: impl FnOnce(SettingKey) -> String + Send,
    ) -> laravel::Result<()> {
        for &key in prerequisites {
            if self.resolve(key).await?.value.is_none() {
                return Err(ConfigPrerequisiteError {
                    prerequisite: key,
                    message: message(key),
                }
                .into());
            }
        }
        Ok(())
    }

    // --- Typed consumer accessors (task 3.3) ------------------------------
    //
    // Every consumer reads through these, per use: a save takes effect on the
    // next call without a restart (D4). A value that somehow fails to parse
    // (garbage written straight into the file) falls back to the REGISTRY
    // DEFAULT with a warning — never a panic, never a silent wrong value.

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

    /// The project directory (add-file-driven-config D7 — read at spawn): the
    /// docroot the connection header tells spawned agents to work in, or
    /// `None` (unset ⇒ the header ships without the docroot line + a warning).
    pub async fn project_dir(&self) -> laravel::Result<Option<String>> {
        Ok(self.resolve(SettingKey::ProjectDir).await?.value)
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
                    "timeout setting resolved to an unparseable value — falling back to the registry default"
                );
                Ok(registry_timeout(key))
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

/// The env-secret STATUS (add-file-driven-config D6 — warned about, never
/// collected): whether the OpenCode server password and the Kanbyte seed
/// token are present in the PROCESS environment. The first-start wizard and
/// the `kanbyte:setup` CLI surface this as a warning when either is unset
/// (spawn auth fails closed / agents can't authenticate); neither door ever
/// collects a secret into kanbyte.env (D5). Read per use (the same live reads
/// the spawn path makes — no caching).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct EnvSecretStatus {
    pub opencode_password_set: bool,
    pub kanbyte_seed_token_set: bool,
}

pub fn env_secret_status() -> EnvSecretStatus {
    EnvSecretStatus {
        opencode_password_set: ["OPENCODE_PASSWORD", "OPENCODE_SERVER_PASSWORD"]
            .iter()
            .any(|name| std::env::var(name).is_ok_and(|value| !value.is_empty())),
        kanbyte_seed_token_set: laravel::config()
            .section::<crate::config::services::KanbyteAuth>()
            .seed_token
            .as_ref()
            .is_some_and(|token| !token.trim().is_empty()),
    }
}

/// The registry default for a timeout whose resolved value somehow failed to
/// parse (garbage written straight into the file) — the sweep still runs on a
/// sane threshold, with a warning (add-file-driven-config D4: the config-tier
/// fallback retired with the settings env tier).
fn registry_timeout(key: SettingKey) -> Duration {
    let seconds = key
        .default_value()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(300);
    Duration::from_secs(seconds)
}

/// The process-env → settings-key map the one-shot first-load migration seeds
/// from (add-file-driven-config D4 — the dev instance's `.env` keys land in
/// kanbyte.env; the env tier itself retires). Secrets are EXCLUDED structurally
/// (OPENCODE_PASSWORD / KANBYTE_SEED_TOKEN stay env-only — D5). Empty values
/// are SKIPPED (an `OPENCODE_MODEL=""` boot reads as UNSET, not a blank pin);
/// booleans normalize the shell-friendly forms (on/1/yes → true; off/0/no →
/// false) so the e2e harness's `KANBYTE_LIVE_SPAWN="on"` survives the seeding.
/// The essential config rides the same path (`KANBYTE_PROJECT_DIR` —
/// enforce-config-dependencies: the e2e instance's first-start migration seeds
/// project_dir, so the suite's ticket fixtures pass the creation gate and the
/// board's guidance dialog stays quiet). The reader is injected for the unit
/// tests (the production path passes `std::env::var`).
fn seed_entries_from_env(read: &dyn Fn(&str) -> Option<String>) -> BTreeMap<String, String> {
    const ENV_KEYS: [(&str, SettingKey); 9] = [
        ("KANBYTE_LIVE_SPAWN", SettingKey::LiveSpawn),
        ("OPENCODE_API_URL", SettingKey::OpencodeApiUrl),
        ("OPENCODE_MODEL", SettingKey::OpencodeModel),
        ("HERDR_BIN", SettingKey::HerdrBin),
        ("HEARTBEAT_TIMEOUT_SECONDS", SettingKey::HeartbeatTimeoutSeconds),
        ("STALL_TIMEOUT_SECONDS", SettingKey::StallTimeoutSeconds),
        ("KANBYTE_HIGH_THINKING", SettingKey::HighThinking),
        ("KANBYTE_API_BASE", SettingKey::KanbyteApiBase),
        ("KANBYTE_PROJECT_DIR", SettingKey::ProjectDir),
    ];
    let mut entries = BTreeMap::new();
    for (name, key) in ENV_KEYS {
        let Some(value) = read(name).map(|value| value.trim().to_string()) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let value = match key.value_type() {
            SettingValueType::Boolean => normalize_boolean(&value),
            _ => value,
        };
        entries.insert(key.as_str().to_string(), value);
    }
    entries
}

/// The boolean normalization (D4 seeding): the recognized shell-friendly forms
/// map to the registry's true/false; anything else passes through raw (the
/// resolver's leniency owns it from there).
fn normalize_boolean(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "1" | "yes" => "true".to_string(),
        "false" | "off" | "0" | "no" => "false".to_string(),
        _ => value.trim().to_string(),
    }
}

/// The db-override → file-entry migration (D4, leg (a)): known keys only
/// (unknown rows are skipped — they were never settings), secrets EXCLUDED
/// (D5), blank values skipped (a blank override reads as unset, not a tier).
/// The caller `extend`s these ON TOP of the env seeding, so a db override
/// WINS on conflict (the dev instance's `theme=db:dark` lands as
/// `theme = dark`). Pure — the unit tests feed it fabricated overrides
/// without a database.
fn seed_entries_from_db(overrides: &[SettingOverride]) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    for stored in overrides {
        if let Some(key) =
            SettingKey::parse(&stored.key).filter(|key| !key.is_secret() && !stored.value.trim().is_empty())
        {
            entries.insert(key.as_str().to_string(), stored.value.clone());
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The env seeding (D4): the dev trio + the tuning keys land in the file
    /// entries, secrets excluded, empties skipped, booleans normalized.
    #[test]
    fn the_env_seeding_preserves_the_dev_instance_and_excludes_secrets() {
        let env = [
            ("KANBYTE_LIVE_SPAWN", "true"),
            ("OPENCODE_API_URL", "http://127.0.0.1:49374"),
            ("OPENCODE_MODEL", "llama-local/qwen4-35b-a3b-strata"),
            ("HERDR_BIN", "herdr"),
            ("KANBYTE_HIGH_THINKING", "false"),
            ("KANBYTE_API_BASE", "http://127.0.0.1:8000/api"),
            // The essential config (enforce-config-dependencies): the e2e
            // harness's hermetic project dir rides the same seeding path.
            ("KANBYTE_PROJECT_DIR", "/srv/e2e-project"),
            // The secrets — EXCLUDED (D5): they stay env-only.
            ("OPENCODE_PASSWORD", "hunter2"),
            ("KANBYTE_SEED_TOKEN", "fake-seed-token"),
        ];
        let entries = seed_entries_from_env(&|name| {
            env.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        });

        assert_eq!(entries.get("live_spawn").map(String::as_str), Some("true"));
        assert_eq!(
            entries.get("opencode_api_url").map(String::as_str),
            Some("http://127.0.0.1:49374")
        );
        assert_eq!(
            entries.get("opencode_model").map(String::as_str),
            Some("llama-local/qwen4-35b-a3b-strata")
        );
        assert_eq!(entries.get("herdr_bin").map(String::as_str), Some("herdr"));
        assert_eq!(entries.get("high_thinking").map(String::as_str), Some("false"));
        assert_eq!(
            entries.get("kanbyte_api_base").map(String::as_str),
            Some("http://127.0.0.1:8000/api")
        );
        assert_eq!(
            entries.get("project_dir").map(String::as_str),
            Some("/srv/e2e-project"),
            "the essential config seeds through the same path"
        );
        assert!(!entries.contains_key("opencode_password"), "secrets never seed");
        assert!(
            !entries.contains_key("kanbyte_seed_token"),
            "the seed token is not a settings key"
        );
    }

    #[test]
    fn the_env_seeding_skips_empties_and_normalizes_shell_booleans() {
        let env = [
            ("OPENCODE_MODEL", ""),
            ("KANBYTE_LIVE_SPAWN", "on"),
            ("KANBYTE_HIGH_THINKING", "off"),
        ];
        let entries = seed_entries_from_env(&|name| {
            env.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        });

        assert!(!entries.contains_key("opencode_model"), "an empty value stays unset");
        assert_eq!(entries.get("live_spawn").map(String::as_str), Some("true"), "on → true");
        assert_eq!(
            entries.get("high_thinking").map(String::as_str),
            Some("false"),
            "off → false"
        );

        // Nothing present at all: nothing to seed (a fresh install → onboarding).
        let entries = seed_entries_from_env(&|_| None);
        assert!(entries.is_empty());
    }

    #[test]
    fn the_boolean_normalization_covers_the_recognized_forms() {
        for value in ["true", "TRUE", "on", "1", "yes", "Yes"] {
            assert_eq!(normalize_boolean(value), "true", "{value} → true");
        }
        for value in ["false", "FALSE", "off", "0", "no"] {
            assert_eq!(normalize_boolean(value), "false", "{value} → false");
        }
        assert_eq!(normalize_boolean("maybe"), "maybe", "unrecognized passes through raw");
    }

    /// The db migration (D4 leg (a)): known overrides land as file entries,
    /// secrets + unknown keys + blanks are skipped — fabricated overrides, no
    /// database.
    #[test]
    fn the_db_migration_carries_known_overrides_and_skips_the_rest() {
        let ovr = |key: &str, value: &str| SettingOverride {
            key: key.to_string(),
            value: value.to_string(),
            updated_by: "human-UI".to_string(),
        };
        let overrides = [
            ovr("theme", "dark"),
            ovr("live_spawn", "true"),
            // A secret override — EXCLUDED (D5).
            ovr("opencode_password", "hunter2"),
            // An unknown key — never a settings key, skipped.
            ovr("not_a_key", "whatever"),
            // A blank value — reads as unset, skipped.
            ovr("herdr_bin", "   "),
        ];
        let entries = seed_entries_from_db(&overrides);

        assert_eq!(entries.get("theme").map(String::as_str), Some("dark"));
        assert_eq!(entries.get("live_spawn").map(String::as_str), Some("true"));
        assert!(!entries.contains_key("opencode_password"), "secrets never migrate");
        assert!(!entries.contains_key("not_a_key"), "unknown keys never migrate");
        assert!(!entries.contains_key("herdr_bin"), "a blank override stays unset");
    }

    /// The db migration wins on conflict (D4): the caller `extend`s these over
    /// the env seeding, so a db override replaces the env value.
    #[test]
    fn the_db_migration_wins_over_the_env_seeding_on_conflict() {
        let env = [("OPENCODE_API_URL", "http://127.0.0.1:4096")];
        let mut entries = seed_entries_from_env(&|name| {
            env.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        });
        let overrides = [SettingOverride {
            key: "opencode_api_url".to_string(),
            value: "http://127.0.0.1:49374".to_string(),
            updated_by: "human-UI".to_string(),
        }];
        entries.extend(seed_entries_from_db(&overrides));

        assert_eq!(
            entries.get("opencode_api_url").map(String::as_str),
            Some("http://127.0.0.1:49374"),
            "the db override lands on top of the env value"
        );
    }
}
