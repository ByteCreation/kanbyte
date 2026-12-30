//! Settings domain (add-settings-page; D1/D7; reworked file-driven by
//! add-file-driven-config D4): the settings registry + validation, and the
//! (now retired-but-untouched) override store port the one-shot first-load
//! migration reads.
//!
//! The registry maps every configurable key to its metadata (group, label,
//! value type, validation rules, secret flag, take-effect semantics) and
//! validates candidate values. Settings STORAGE is the kanbyte.env file (the
//! settings service resolves file → default); the db override store retired
//! (the port + adapter stay for the migration's one-shot read — the table is
//! forward-only, untouched). Secrets (D5) are refused here structurally —
//! a secret key is never read, stored, or served, and [`SettingKey::validate`]
//! rejects it outright.
//!
//! The port is async (the sqlite adapter is inherently async I/O), written in
//! the desugared `impl Future + Send` form the [`SessionDriver`](super::opencode::SessionDriver)
//! precedent uses, so futures are `Send` and the port stays clippy-clean; it
//! is NOT object-safe — adapters are substituted generically (`R: SettingsRepository`),
//! which the in-module trait tests exercise. Pure: std + internal types only,
//! no framework/DB/HTTP types in signatures.
//!
//! **Reserved namespace (D6)**: `agent.*` keys belong to the gap-G4 change
//! (agent-identity model → avatar/assignment defaults). add-agent-registry
//! lands the first item there — `agent.default_assigned` (the pin-chain tier
//! between the ticket's assigned agent and the global `opencode_model`) — and
//! [`SettingKey::parse`] accepts exactly that key; every other `agent.*` name
//! still refuses (404 at the HTTP layer), so the namespace stays an additive
//! extension point.

use std::fmt;
use std::future::Future;

/// Why a settings-store call failed. Fail-closed: the application layer never
/// guesses; the message carries the cause for the caller (the service turns it
/// into a 500 — a store failure is never silently ignored).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsStoreError {
    /// The store could not complete the call (a storage failure).
    Failed(String),
}

impl fmt::Display for SettingsStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(message) => write!(f, "settings store failure: {message}"),
        }
    }
}

impl std::error::Error for SettingsStoreError {}

/// One stored override row — the store's view of a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingOverride {
    pub key: String,
    pub value: String,
    /// Actor channel of the last write (the store's own audit stamp).
    pub updated_by: String,
}

/// The settings override store port (add-settings-page D1/D7): the db tier of
/// the resolution order. Overrides ONLY — env values and secrets never land
/// here (D5); the change history lives in the append-only event log
/// (`config_changed`), not in the store.
pub trait SettingsRepository {
    /// The key's override, or `None` when it has none. An unknown key simply
    /// has no override (`Ok(None)`) — key knowledge belongs to the registry,
    /// not the store.
    fn get_override(&self, key: &str) -> impl Future<Output = Result<Option<String>, SettingsStoreError>> + Send;

    /// Upserts the key's override, stamping the writing actor channel.
    fn set_override(
        &self,
        key: &str,
        value: &str,
        updated_by: &str,
    ) -> impl Future<Output = Result<(), SettingsStoreError>> + Send;

    /// Clears the key's override (the resolution falls back to env/default —
    /// D1). Clearing a key with no override is a no-op, not an error.
    fn clear_override(&self, key: &str) -> impl Future<Output = Result<(), SettingsStoreError>> + Send;

    /// Every stored override, in key order.
    fn list_overrides(&self) -> impl Future<Output = Result<Vec<SettingOverride>, SettingsStoreError>> + Send;
}

/// The value shape a setting key carries — drives the wire typing of the
/// effective value and which validation branch applies (D8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingValueType {
    /// A fixed choice set (`theme`: light | dark).
    Choice,
    /// `true` / `false`.
    Boolean,
    /// A positive integer.
    Integer,
    /// An `http://` or `https://` URL.
    Url,
    /// A non-empty free string.
    Text,
    /// An env-only secret (D5): never configurable, never served.
    Secret,
}

impl SettingValueType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Choice => "choice",
            Self::Boolean => "boolean",
            Self::Integer => "integer",
            Self::Url => "url",
            Self::Text => "text",
            Self::Secret => "secret",
        }
    }
}

/// Every configurable setting key (add-settings-page D8). The registry:
/// key → group/label/description/value-type/validation/secret/take-effect
/// metadata.
/// Deployment-level values (bind address, published ports, app URL, app key,
/// database/volume paths — D4) are deliberately ABSENT: they stay env-owned
/// per DEPLOYMENT.md. The `agent.*` namespace opened with add-agent-registry
/// (gap G4): `agent.default_assigned` is the first item there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingKey {
    /// Appearance (D3): light | dark; unset = follow the OS. No env tier.
    Theme,
    /// The Go-trigger live-spawn cost gate (`KANBYTE_LIVE_SPAWN`, default off).
    LiveSpawn,
    /// The model freshly spawned sessions run on (`OPENCODE_MODEL`, optional —
    /// unset ⇒ the OpenCode server's own default).
    OpencodeModel,
    /// The OpenCode server base URL (`OPENCODE_API_URL`). NON-secret only —
    /// the server password is env-only (D5).
    OpencodeApiUrl,
    /// Path to the herdr binary (`HERDR_BIN`, default `herdr`).
    HerdrBin,
    /// Silence before the sweep marks a run stalled (`HEARTBEAT_TIMEOUT_SECONDS`).
    HeartbeatTimeoutSeconds,
    /// Grace before a stalled run is recovered (`STALL_TIMEOUT_SECONDS`).
    StallTimeoutSeconds,
    /// Whether reviewers may run on high thinking (`KANBYTE_HIGH_THINKING`).
    HighThinking,
    /// The API base embedded in the connection header (`KANBYTE_API_BASE`).
    KanbyteApiBase,
    /// The OpenCode server password (D5): env-only secret, listed valueless,
    /// never read/stored/served, PUT/DELETE ⇒ 404.
    OpencodePassword,
    /// The default assigned agent (add-agent-registry D3, gap G4): a registry
    /// name (choice — validated against the enabled pool on save), the pin
    /// tier between the ticket's assigned agent and the global
    /// `opencode_model`. No env tier; unset ⇒ the chain falls through.
    AgentDefaultAssigned,
    /// The project directory (add-file-driven-config D7): the docroot all
    /// agent work defaults output to — the production steering the connection
    /// header carries. APPENDS LAST in [`ALL`](Self::ALL) so the positional
    /// pins stay stable; unset ⇒ the header ships without the docroot line.
    ProjectDir,
}

impl SettingKey {
    /// Every key in registry order (the page lists them in this order, grouped).
    /// `ProjectDir` APPENDS LAST (add-file-driven-config D7): the positional
    /// pins (tests/settings_page.rs) stay stable. The nav invariant is the
    /// GROUP's first-appearance position: `ProjectDir` now homes its OWN
    /// "Project" group (enforce-config-dependencies Batch F), first appearing
    /// at index 11 — the pure first-appearance order would trail Developer,
    /// but the essential-first pinning (Batch E: the essential-carrying group
    /// leads the nav; the Project group carries the essential set) places it
    /// on TOP, so the Developer group STILL renders as the LAST nav section.
    pub const ALL: [SettingKey; 12] = [
        SettingKey::Theme,
        SettingKey::OpencodeModel,
        SettingKey::OpencodeApiUrl,
        SettingKey::HerdrBin,
        SettingKey::HeartbeatTimeoutSeconds,
        SettingKey::StallTimeoutSeconds,
        SettingKey::HighThinking,
        SettingKey::KanbyteApiBase,
        SettingKey::OpencodePassword,
        SettingKey::AgentDefaultAssigned,
        SettingKey::LiveSpawn,
        SettingKey::ProjectDir,
    ];

    /// The essential-config subset (enforce-config-dependencies decision 9):
    /// the prerequisite set gating the config-DEPENDENT ACTIONS — ticket
    /// creation today; the board's guidance dialog + the amber header
    /// indicator key off it (data-driven: the set grows → every dependent
    /// door + the guidance follow). DISTINCT from the wizard's D6 min-set
    /// (`project_dir` + `opencode_api_url` + `opencode_model` — the
    /// COLLECTION set; endpoint/model gate agent READINESS, which the
    /// `live_spawn` gate + the spawn-time warnings own). No blanket gate:
    /// each dependent action declares ITS OWN prerequisite(s) — a future
    /// action that needs more declares more.
    pub const ESSENTIAL: &'static [SettingKey] = &[SettingKey::ProjectDir];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::LiveSpawn => "live_spawn",
            Self::OpencodeModel => "opencode_model",
            Self::OpencodeApiUrl => "opencode_api_url",
            Self::HerdrBin => "herdr_bin",
            Self::HeartbeatTimeoutSeconds => "heartbeat_timeout_seconds",
            Self::StallTimeoutSeconds => "stall_timeout_seconds",
            Self::HighThinking => "high_thinking",
            Self::KanbyteApiBase => "kanbyte_api_base",
            Self::OpencodePassword => "opencode_password",
            Self::AgentDefaultAssigned => "agent.default_assigned",
            Self::ProjectDir => "project_dir",
        }
    }

    /// Parses a key string; `None` for unknown keys and for every `agent.*`
    /// name EXCEPT `agent.default_assigned` (add-agent-registry landed the
    /// first item in the reserved namespace; the rest still refuse — 404 at
    /// the HTTP layer, so the namespace stays an additive extension point).
    pub fn parse(value: &str) -> Option<SettingKey> {
        SettingKey::ALL.into_iter().find(|key| key.as_str() == value)
    }

    /// The page group (data-driven from the registry — new groups are additive;
    /// the Agents group opened with add-agent-registry, gap G4; the Developer
    /// group — the home for developer-facing settings — with
    /// add-developer-section-deep-links).
    pub fn group(self) -> &'static str {
        match self {
            Self::Theme => "Appearance",
            Self::LiveSpawn => "Developer",
            Self::AgentDefaultAssigned => "Agents",
            // enforce-config-dependencies Batch F: project_dir homes its own
            // "Project" group (the owner's "Project as top nav item"); the
            // essential-first pinning (Batch E) places it on TOP automatically
            // (the Project group carries the essential set).
            Self::ProjectDir => "Project",
            _ => "Agent runtime",
        }
    }

    /// The group's pane helper text (redesign-settings-page D2): the
    /// description line the settings shell renders under a section heading.
    /// `None` = the group carries no description — the pane renders without
    /// the helper line (graceful), so a future group added to
    /// [`group`](Self::group) without a description entry keeps working.
    pub fn group_description(group: &str) -> Option<&'static str> {
        match group {
            "Appearance" => Some(
                "How kanbyte looks to you — the theme applies as soon as it's set; unset follows your OS preference.",
            ),
            "Agent runtime" => Some(
                "How kanbyte reaches the agent runtime — model pins, endpoints, and the stall sweep's timing. Every value takes effect live.",
            ),
            "Agents" => Some(
                "The agent registry kanbyte may assign work to, and the default assigned agent new tickets fall back to.",
            ),
            "Project" => Some(
                "The project kanbyte works on — project_dir is the docroot its prompts, workspaces, and production files resolve under (read at spawn, connection header + discovery).",
            ),
            "Developer" => Some(
                "Developer-facing settings — kanbyte's own development and supervision switches, starting with the Go-trigger live-spawn cost gate. Every value takes effect live.",
            ),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Theme => "Theme",
            Self::LiveSpawn => "Live spawn",
            Self::OpencodeModel => "Default model",
            Self::OpencodeApiUrl => "OpenCode API URL",
            Self::HerdrBin => "herdr binary",
            Self::HeartbeatTimeoutSeconds => "Heartbeat timeout (seconds)",
            Self::StallTimeoutSeconds => "Stall timeout (seconds)",
            Self::HighThinking => "High thinking",
            Self::KanbyteApiBase => "Kanbyte API base",
            Self::OpencodePassword => "OpenCode password",
            Self::AgentDefaultAssigned => "Default assigned agent",
            Self::ProjectDir => "Project directory",
        }
    }

    /// The item's "what this does" line (restructure-settings-rows D1): the
    /// concise description the settings row renders beneath its name/control
    /// (design D6 — a visible line, not a hover tooltip) and the wire carries
    /// as `description`. Every key carries one — the unit test pins it.
    pub fn description(self) -> &'static str {
        match self {
            Self::Theme => {
                "The app's color scheme — light or dark. Unset follows your OS preference; the choice applies as soon as it's set."
            }
            Self::LiveSpawn => "Gates whether Go may spawn real agents — the live-run cost control. Off by default.",
            Self::OpencodeModel => {
                "The default model stages use when no stage model is selected — providerID/modelID. Unset falls back to the OpenCode server's own default."
            }
            Self::OpencodeApiUrl => {
                "The OpenCode server's base URL — the endpoint kanbyte drives agent sessions through."
            }
            Self::HerdrBin => "The herdr binary kanbyte uses for agent tabs and ticket workspaces.",
            Self::HeartbeatTimeoutSeconds => {
                "How long a run may stay silent before the supervisor sweep marks it stalled."
            }
            Self::StallTimeoutSeconds => {
                "The grace period after a stall before the supervisor recovers the run (nudge, then retry/regenerate)."
            }
            Self::HighThinking => {
                "Whether reviewer sub-agents may run on high thinking — falling back to the best available level, recorded, when unavailable."
            }
            Self::KanbyteApiBase => {
                "The API base embedded in the connection header that spawned agents call kanbyte back through."
            }
            Self::OpencodePassword => {
                "The OpenCode server password — an env-only secret; never configurable or served through settings."
            }
            Self::AgentDefaultAssigned => {
                "The default assigned agent new tickets fall back to — the pin tier between the ticket's assigned agent and the global opencode_model."
            }
            Self::ProjectDir => {
                "The project directory all agent work defaults output to — the production docroot the connection header tells spawned agents to work in."
            }
        }
    }

    pub fn value_type(self) -> SettingValueType {
        match self {
            Self::Theme | Self::AgentDefaultAssigned => SettingValueType::Choice,
            Self::LiveSpawn | Self::HighThinking => SettingValueType::Boolean,
            Self::HeartbeatTimeoutSeconds | Self::StallTimeoutSeconds => SettingValueType::Integer,
            Self::OpencodeApiUrl | Self::KanbyteApiBase => SettingValueType::Url,
            Self::OpencodeModel | Self::HerdrBin | Self::ProjectDir => SettingValueType::Text,
            Self::OpencodePassword => SettingValueType::Secret,
        }
    }

    /// Secret keys (D5): env-only, never configurable through the settings
    /// surface — PUT/DELETE on them is a 404, and the value is never read,
    /// stored, or served.
    pub fn is_secret(self) -> bool {
        matches!(self, Self::OpencodePassword)
    }

    /// Whether the key is part of the ESSENTIAL config subset (enforce-config-
    /// dependencies decision 9 — `project_dir` today). Data-driven off
    /// [`ESSENTIAL`](Self::ESSENTIAL): the settings listing exposes it (an
    /// additive `essential` wire field) so the Settings page can pin the
    /// essential-carrying group(s) to the TOP of the nav and carry the amber
    /// "has to be filled in" note on unset essential rows — the set grows →
    /// both follow (Batch E decisions 15/16).
    pub fn is_essential(self) -> bool {
        Self::ESSENTIAL.contains(&self)
    }

    /// The key's validation rules, as the human-readable form the page and the
    /// API docs show (the machine-checked form is [`validate`](Self::validate)).
    pub fn validation(self) -> &'static str {
        match self {
            Self::Theme => "'light' | 'dark' (unset follows the OS)",
            Self::LiveSpawn | Self::HighThinking => "true | false",
            Self::HeartbeatTimeoutSeconds | Self::StallTimeoutSeconds => "positive integer (seconds)",
            Self::OpencodeModel => "non-empty providerID/modelID string",
            Self::OpencodeApiUrl | Self::KanbyteApiBase => "http(s) URL",
            Self::HerdrBin => "non-empty string",
            Self::OpencodePassword => "env-only secret — not configurable here",
            Self::AgentDefaultAssigned => "an enabled agent's name (the Agents pool), or unset",
            Self::ProjectDir => "non-empty absolute path",
        }
    }

    /// How the item takes effect (D4): every page item is read per use by its
    /// consumer, so every override takes effect live — on the next use, no
    /// restart. The parenthetical names the reading consumer.
    pub fn takes_effect(self) -> &'static str {
        match self {
            Self::Theme => "live (applies immediately)",
            Self::LiveSpawn => "live (read on Go)",
            Self::OpencodeModel => "live (read at spawn)",
            Self::OpencodeApiUrl => "live (read per call)",
            Self::HerdrBin => "live (read per invocation)",
            Self::HeartbeatTimeoutSeconds | Self::StallTimeoutSeconds => "live (read per sweep)",
            Self::HighThinking => "live (read at roster spawn)",
            Self::KanbyteApiBase => "live (read at spawn, connection header)",
            Self::OpencodePassword => "live (read per call, env-only)",
            Self::AgentDefaultAssigned => "live (read at spawn)",
            Self::ProjectDir => "live (read at spawn, connection header + discovery)",
        }
    }

    /// The key's declared config prerequisites (enforce-config-dependencies
    /// 1.1 — the declarative registry field): the keys that must be SET
    /// before this item can be saved. A new item declares its prerequisites
    /// here and inherits enforcement through the shared guard — automatic for
    /// current AND future items (the universality hook). TODAY every key
    /// returns an empty slice: the only hard dependency is endpoint→setting
    /// (`project_dir` → the prompts write doors + ticket creation, declared
    /// at the doors — design.md §map); the exhaustive match keeps a future
    /// key's declaration a compile-time decision.
    pub fn prerequisites(self) -> &'static [SettingKey] {
        match self {
            Self::Theme
            | Self::LiveSpawn
            | Self::OpencodeModel
            | Self::OpencodeApiUrl
            | Self::HerdrBin
            | Self::HeartbeatTimeoutSeconds
            | Self::StallTimeoutSeconds
            | Self::HighThinking
            | Self::KanbyteApiBase
            | Self::OpencodePassword
            | Self::AgentDefaultAssigned
            | Self::ProjectDir => &[],
        }
    }

    /// The built-in default — the final tier of the resolution order (D1).
    /// `None` = no default: theme (unset = follow the OS, D3), the optional
    /// model pin (unset ⇒ the OpenCode server's default), the default assigned
    /// agent (unset ⇒ the pin chain falls through), the project directory
    /// (unset ⇒ the connection header ships without the docroot line, D7),
    /// and the secret (never read — D5). Mirrors the config-section defaults
    /// in `src/config/services.rs`.
    pub fn default_value(self) -> Option<&'static str> {
        match self {
            Self::Theme
            | Self::OpencodeModel
            | Self::OpencodePassword
            | Self::AgentDefaultAssigned
            | Self::ProjectDir => None,
            Self::LiveSpawn => Some("false"),
            Self::OpencodeApiUrl => Some("http://127.0.0.1:4096"),
            Self::HerdrBin => Some("herdr"),
            Self::HeartbeatTimeoutSeconds => Some("300"),
            Self::StallTimeoutSeconds => Some("600"),
            Self::HighThinking => Some("true"),
            Self::KanbyteApiBase => Some("http://127.0.0.1:8000/api"),
        }
    }

    /// Validates a candidate override value against the key's rules (D8). The
    /// error message names what the value must be — the service surfaces it as
    /// the 422 reason. Secret keys are refused here structurally (D5): they
    /// are not configurable, period.
    pub fn validate(self, value: &str) -> Result<(), String> {
        match self {
            Self::Theme => match value {
                "light" | "dark" => Ok(()),
                _ => Err("expected 'light' or 'dark'".to_string()),
            },
            Self::LiveSpawn | Self::HighThinking => match value.trim().to_ascii_lowercase().as_str() {
                "true" | "false" => Ok(()),
                _ => Err("expected true or false".to_string()),
            },
            Self::HeartbeatTimeoutSeconds | Self::StallTimeoutSeconds => match value.trim().parse::<i64>() {
                Ok(seconds) if seconds > 0 => Ok(()),
                _ => Err("expected a positive integer (seconds)".to_string()),
            },
            Self::OpencodeModel => {
                let trimmed = value.trim();
                if trimmed.is_empty() || !trimmed.contains('/') {
                    Err("expected a non-empty providerID/modelID string".to_string())
                } else {
                    Ok(())
                }
            }
            Self::OpencodeApiUrl | Self::KanbyteApiBase => {
                if is_http_url(value) {
                    Ok(())
                } else {
                    Err("expected an http(s) URL".to_string())
                }
            }
            Self::HerdrBin => {
                if value.trim().is_empty() {
                    Err("expected a non-empty string".to_string())
                } else {
                    Ok(())
                }
            }
            Self::OpencodePassword => Err("secret keys are not configurable through settings".to_string()),
            Self::AgentDefaultAssigned => {
                // The name shape (the registry's unique-name rule); the POOL
                // membership check (enabled entries only) lives in the service's
                // save path — the domain stays pure (no store access).
                let trimmed = value.trim();
                if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) || trimmed.chars().count() > 64 {
                    Err("expected an enabled agent's name (no whitespace, max 64 chars)".to_string())
                } else {
                    Ok(())
                }
            }
            Self::ProjectDir => {
                // add-file-driven-config D7: a non-empty ABSOLUTE path — a
                // relative docroot would steer agents into an unknown CWD.
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    Err("expected a non-empty absolute path".to_string())
                } else if std::path::Path::new(trimmed).is_absolute() {
                    Ok(())
                } else {
                    Err("expected a non-empty absolute path".to_string())
                }
            }
        }
    }
}

/// Where an effective value came from — the resolution order's tiers
/// (add-file-driven-config D4): the kanbyte.env file wins, then the built-in
/// default. (`Env` survives for the secret alone — D5: env-only, valueless.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingSource {
    /// The kanbyte.env file carries the key's entry.
    File,
    /// The env tier supplied the value — secrets only (D5: env-only, never
    /// read into the file). No settings key resolves here any more.
    Env,
    /// No file entry; the built-in default applies (or the value is unset —
    /// theme follows the OS, D3).
    Default,
}

impl SettingSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Env => "env",
            Self::Default => "default",
        }
    }
}

/// One key's resolved state: the effective raw value (`None` = unset — the
/// theme follows the OS, the optional model pin is absent, a secret is never
/// read) and the tier it came from. The service resolves per use (D4); this
/// value object is the resolution result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSetting {
    pub key: SettingKey,
    pub value: Option<String>,
    pub source: SettingSource,
}

/// An `http://` or `https://` URL with a non-empty host (the scheme + host are
/// all the page's consumers rely on; path/query suffixes are allowed).
fn is_http_url(value: &str) -> bool {
    let rest = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"))
        .unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In-memory fake: the trait contract's test double — a plain store,
    /// exactly what the sqlite adapter must reproduce (set/get round-trip,
    /// clear falls back, list shape, unknown-key behavior). The `Mutex` keeps
    /// the futures `Send` (the port's bound) with the guard scoped inside each
    /// method — no borrow lives across an await point.
    #[derive(Default)]
    struct InMemorySettings {
        rows: std::sync::Mutex<Vec<(String, String, String)>>,
    }

    impl SettingsRepository for InMemorySettings {
        async fn get_override(&self, key: &str) -> Result<Option<String>, SettingsStoreError> {
            let rows = self.rows.lock().unwrap();
            Ok(rows
                .iter()
                .find(|(stored, _, _)| stored == key)
                .map(|(_, value, _)| value.clone()))
        }

        async fn set_override(&self, key: &str, value: &str, updated_by: &str) -> Result<(), SettingsStoreError> {
            let mut rows = self.rows.lock().unwrap();
            match rows.iter_mut().find(|(stored, _, _)| stored == key) {
                Some(row) => {
                    row.1 = value.to_string();
                    row.2 = updated_by.to_string();
                }
                None => rows.push((key.to_string(), value.to_string(), updated_by.to_string())),
            }
            Ok(())
        }

        async fn clear_override(&self, key: &str) -> Result<(), SettingsStoreError> {
            let mut rows = self.rows.lock().unwrap();
            rows.retain(|(stored, _, _)| stored != key);
            Ok(())
        }

        async fn list_overrides(&self) -> Result<Vec<SettingOverride>, SettingsStoreError> {
            let rows = self.rows.lock().unwrap();
            Ok(rows
                .iter()
                .map(|(key, value, updated_by)| SettingOverride {
                    key: key.clone(),
                    value: value.clone(),
                    updated_by: updated_by.clone(),
                })
                .collect())
        }
    }

    /// Adapter-agnostic store lifecycle: the same code drives any
    /// `SettingsRepository` (the swap pattern — generic because the port is
    /// async, see the module docs).
    async fn store_roundtrip<R: SettingsRepository + ?Sized>(repo: &R, key: &str) {
        repo.set_override(key, "dark", "human-UI").await.unwrap();
        assert_eq!(repo.get_override(key).await.unwrap(), Some("dark".to_string()));
        repo.clear_override(key).await.unwrap();
        assert_eq!(repo.get_override(key).await.unwrap(), None, "clear falls back");
    }

    #[tokio::test]
    async fn set_get_round_trips_the_override() {
        let store = InMemorySettings::default();

        store.set_override("theme", "dark", "human-UI").await.unwrap();

        assert_eq!(store.get_override("theme").await.unwrap(), Some("dark".to_string()));
        assert_eq!(
            store.list_overrides().await.unwrap(),
            [SettingOverride {
                key: "theme".to_string(),
                value: "dark".to_string(),
                updated_by: "human-UI".to_string(),
            }],
            "the list carries the override's write stamp"
        );
    }

    #[tokio::test]
    async fn set_overwrites_in_place_and_clear_falls_back() {
        let store = InMemorySettings::default();

        store
            .set_override("live_spawn", "true", "Overseer-Agent")
            .await
            .unwrap();
        store.set_override("live_spawn", "false", "human-UI").await.unwrap();
        assert_eq!(
            store.get_override("live_spawn").await.unwrap(),
            Some("false".to_string())
        );
        assert_eq!(store.list_overrides().await.unwrap().len(), 1, "one row per key");

        store.clear_override("live_spawn").await.unwrap();
        assert_eq!(store.get_override("live_spawn").await.unwrap(), None);
        assert!(store.list_overrides().await.unwrap().is_empty());
        // Clearing again is a no-op, not an error (the trait's contract).
        store.clear_override("live_spawn").await.unwrap();
        assert!(store.list_overrides().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn unknown_keys_simply_have_no_override() {
        let store = InMemorySettings::default();
        store.set_override("theme", "light", "human-UI").await.unwrap();

        // The store is key-agnostic: an unknown key reads as no override, and
        // clearing it is a no-op — key knowledge lives in the registry.
        assert_eq!(store.get_override("not_a_key").await.unwrap(), None);
        store.clear_override("not_a_key").await.unwrap();
        assert_eq!(store.list_overrides().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_trait_is_substitutable_across_adapters() {
        // The same generic lifecycle runs against any implementation — the B8
        // swap pattern, generic instead of `dyn` (async port).
        let store = InMemorySettings::default();
        store_roundtrip(&store, "theme").await;
    }

    #[test]
    fn every_key_round_trips_its_string_and_metadata() {
        for key in SettingKey::ALL {
            assert!(
                SettingKey::parse(key.as_str()) == Some(key),
                "{} round-trips",
                key.as_str()
            );
            assert!(!key.group().is_empty());
            assert!(!key.label().is_empty());
            assert!(!key.validation().is_empty());
            assert!(
                key.takes_effect().starts_with("live"),
                "every item takes effect live (D4)"
            );
        }
        assert_eq!(SettingKey::ALL.len(), 12);
    }

    #[test]
    fn every_registry_group_carries_a_pane_description() {
        for key in SettingKey::ALL {
            let description = SettingKey::group_description(key.group())
                .unwrap_or_else(|| panic!("the {} group carries a description", key.group()));
            assert!(!description.is_empty());
        }
        // Absence is graceful: a group the registry does not know (a future
        // group added to `group()` without a description entry) carries None —
        // the pane renders without the helper line.
        assert_eq!(SettingKey::group_description("Not a registry group"), None);
    }

    #[test]
    fn every_key_carries_a_description() {
        // restructure-settings-rows D1: the per-item "what this does" line —
        // every key in ALL carries one (the wire type's non-null `description`
        // rests on this; the exact strings are pinned by design D1).
        for key in SettingKey::ALL {
            assert!(!key.description().is_empty(), "{} carries a description", key.as_str());
        }
    }

    #[test]
    fn the_default_model_item_carries_its_renamed_label_and_fallback_description() {
        // refine-settings-prompts-and-stage-models item 1: with per-stage
        // models landing, the global `opencode_model` becomes the DEFAULT/
        // fallback below a selected stage model — the display label says so.
        // The KEY stays `opencode_model` (renaming it would break the
        // committed kanbyte.env files + the D8 discovery wiring).
        assert_eq!(SettingKey::OpencodeModel.label(), "Default model");
        assert_eq!(
            SettingKey::OpencodeModel.as_str(),
            "opencode_model",
            "the key is unchanged"
        );
        let description = SettingKey::OpencodeModel.description();
        assert!(
            description.contains("default model stages use when no stage model is selected"),
            "the description carries the fallback-below-a-stage-model semantics: {description}"
        );
        assert!(
            description.contains("falls back to the OpenCode server's own default"),
            "the unset fallback story stays: {description}"
        );
    }

    #[test]
    fn the_developer_group_homes_live_spawn_and_renders_last() {
        // add-developer-section-deep-links D1: the Developer group homes the
        // developer-facing settings — today `live_spawn` and only it. Batch F
        // (enforce-config-dependencies) lifted `project_dir` into its OWN
        // "Project" group (the owner's "Project as top nav item"); every other
        // key's group is unchanged (add-file-driven-config D7 appended it to
        // the Agent runtime group first — the move is additive to the registry).
        let expected: [(SettingKey, &str); 12] = [
            (SettingKey::Theme, "Appearance"),
            (SettingKey::OpencodeModel, "Agent runtime"),
            (SettingKey::OpencodeApiUrl, "Agent runtime"),
            (SettingKey::HerdrBin, "Agent runtime"),
            (SettingKey::HeartbeatTimeoutSeconds, "Agent runtime"),
            (SettingKey::StallTimeoutSeconds, "Agent runtime"),
            (SettingKey::HighThinking, "Agent runtime"),
            (SettingKey::KanbyteApiBase, "Agent runtime"),
            (SettingKey::OpencodePassword, "Agent runtime"),
            (SettingKey::AgentDefaultAssigned, "Agents"),
            (SettingKey::LiveSpawn, "Developer"),
            (SettingKey::ProjectDir, "Project"),
        ];
        for (key, group) in expected {
            assert_eq!(key.group(), group, "{} groups as pinned", key.as_str());
        }
        // The nav invariant (add-file-driven-config D7 + Batch E): the nav
        // renders one item per GROUP in first-appearance order — `project_dir`
        // APPENDS LAST in the registry (positional-pin stability), so the
        // pure first-appearance order trails Developer; the essential-first
        // pinning (Batch E — the Project group carries the essential set)
        // places Project on TOP, and the Developer-last render holds.
        assert_eq!(SettingKey::ALL.last(), Some(&SettingKey::ProjectDir));
        assert_eq!(
            SettingKey::ALL.iter().position(|key| key.group() == "Developer"),
            Some(10),
            "the Developer group's first item still precedes project_dir"
        );
    }

    #[test]
    fn the_agent_namespace_accepts_only_the_default_assigned_key() {
        // add-agent-registry (gap G4) lifted the parse guard for exactly one
        // key: `agent.default_assigned` parses, and every OTHER `agent.*` name
        // still refuses (404 at the HTTP layer — the namespace stays an
        // additive extension point).
        assert_eq!(
            SettingKey::parse("agent.default_assigned"),
            Some(SettingKey::AgentDefaultAssigned)
        );
        assert_eq!(SettingKey::parse("agent.avatar"), None);
        assert_eq!(SettingKey::parse("agent."), None);
        assert_eq!(SettingKey::parse("agent.default_assigned_x"), None);
        assert_eq!(SettingKey::parse("theme"), Some(SettingKey::Theme));
        assert_eq!(SettingKey::parse("nonsense"), None);
    }

    #[test]
    fn secrets_are_flagged_and_the_only_secret_is_the_password() {
        assert!(SettingKey::OpencodePassword.is_secret());
        for key in SettingKey::ALL {
            assert_eq!(key.is_secret(), key == SettingKey::OpencodePassword);
        }
    }

    #[test]
    fn validation_accepts_valid_values_and_refuses_invalid_ones() {
        assert!(SettingKey::Theme.validate("light").is_ok());
        assert!(SettingKey::Theme.validate("dark").is_ok());
        assert!(SettingKey::Theme.validate("Light").is_err());
        assert!(SettingKey::Theme.validate("").is_err());

        assert!(SettingKey::LiveSpawn.validate("true").is_ok());
        assert!(SettingKey::LiveSpawn.validate("false").is_ok());
        assert!(
            SettingKey::LiveSpawn.validate(" TRUE ").is_ok(),
            "trim + case are lenient"
        );
        assert!(SettingKey::LiveSpawn.validate("yes").is_err());
        assert!(SettingKey::HighThinking.validate("1").is_err());

        assert!(SettingKey::HeartbeatTimeoutSeconds.validate("300").is_ok());
        assert!(
            SettingKey::HeartbeatTimeoutSeconds.validate("0").is_err(),
            "positive only"
        );
        assert!(SettingKey::HeartbeatTimeoutSeconds.validate("-5").is_err());
        assert!(SettingKey::HeartbeatTimeoutSeconds.validate("soon").is_err());
        assert!(SettingKey::StallTimeoutSeconds.validate("600").is_ok());

        assert!(SettingKey::OpencodeModel.validate("llama-local/qwen4").is_ok());
        assert!(SettingKey::OpencodeModel.validate("").is_err());
        assert!(SettingKey::OpencodeModel.validate("no-slash").is_err());

        assert!(SettingKey::OpencodeApiUrl.validate("http://127.0.0.1:4096").is_ok());
        assert!(
            SettingKey::OpencodeApiUrl
                .validate("https://opencode.example.dev/v1")
                .is_ok()
        );
        assert!(SettingKey::OpencodeApiUrl.validate("ftp://example.dev").is_err());
        assert!(SettingKey::OpencodeApiUrl.validate("http://").is_err(), "host required");
        assert!(SettingKey::KanbyteApiBase.validate("http://127.0.0.1:8000/api").is_ok());

        assert!(SettingKey::HerdrBin.validate("herdr").is_ok());
        assert!(SettingKey::HerdrBin.validate("/opt/herdr/bin").is_ok());
        assert!(SettingKey::HerdrBin.validate("  ").is_err());

        // D5: the secret key is refused structurally — never valid.
        assert!(SettingKey::OpencodePassword.validate("anything").is_err());

        // add-agent-registry: the name shape (the pool membership check lives
        // in the service's save path — the domain stays pure).
        assert!(SettingKey::AgentDefaultAssigned.validate("spec-writer").is_ok());
        assert!(SettingKey::AgentDefaultAssigned.validate("").is_err());
        assert!(SettingKey::AgentDefaultAssigned.validate("two words").is_err());
        assert!(SettingKey::AgentDefaultAssigned.validate(&"x".repeat(65)).is_err());
    }

    #[test]
    fn defaults_mirror_the_config_sections() {
        assert_eq!(SettingKey::Theme.default_value(), None, "unset = follow the OS (D3)");
        assert_eq!(SettingKey::LiveSpawn.default_value(), Some("false"));
        assert_eq!(
            SettingKey::OpencodeModel.default_value(),
            None,
            "unset ⇒ server default"
        );
        assert_eq!(
            SettingKey::OpencodeApiUrl.default_value(),
            Some("http://127.0.0.1:4096")
        );
        assert_eq!(SettingKey::HerdrBin.default_value(), Some("herdr"));
        assert_eq!(SettingKey::HeartbeatTimeoutSeconds.default_value(), Some("300"));
        assert_eq!(SettingKey::StallTimeoutSeconds.default_value(), Some("600"));
        assert_eq!(SettingKey::HighThinking.default_value(), Some("true"));
        assert_eq!(
            SettingKey::KanbyteApiBase.default_value(),
            Some("http://127.0.0.1:8000/api")
        );
        assert_eq!(SettingKey::OpencodePassword.default_value(), None, "never read (D5)");
        assert_eq!(
            SettingKey::AgentDefaultAssigned.default_value(),
            None,
            "unset ⇒ the pin chain falls through (add-agent-registry D3)"
        );
    }

    #[test]
    fn every_current_key_declares_no_prerequisites() {
        // enforce-config-dependencies 1.1: the declarative hook's honest
        // today-state — every key returns an empty slice (the only hard
        // dependency is endpoint→setting, declared at the doors). A future
        // key's declaration is a compile-time decision (the exhaustive
        // match); the essential-config subset is the ticket door's + the
        // guidance's (decision 9 — project_dir only today).
        for key in SettingKey::ALL {
            assert!(
                key.prerequisites().is_empty(),
                "{} declares no prerequisites today",
                key.as_str()
            );
        }
        assert_eq!(SettingKey::ESSENTIAL, &[SettingKey::ProjectDir]);
    }
}
