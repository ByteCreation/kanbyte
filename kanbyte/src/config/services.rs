use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// OpenCode HTTP API (Phase D integration; placeholder config now).
#[derive(Debug, Clone, Section)]
pub struct OpenCode {
    /// Base URL of the OpenCode server that hosts agent sessions.
    #[env("OPENCODE_API_URL", default = "http://127.0.0.1:4096")]
    pub api_url: String,

    /// Per-request timeout for OpenCode API calls.
    #[env("OPENCODE_TIMEOUT_SECONDS", seconds, default = 30)]
    pub timeout: ExactDuration,

    /// The model freshly spawned sessions run on (add-live-agent-spawn):
    /// `providerID/modelID` (e.g. `llama-local/qwen4-35b-a3b-strata`).
    /// Unset, the OpenCode server's own default applies — on a node whose
    /// server default points at an unreachable provider that would leave
    /// spawned agents unable to think, so kanbyte pins the model explicitly.
    #[env("OPENCODE_MODEL")]
    pub model: Option<String>,
}

/// Scoped-token auth bootstrap (Phase E-1a; task 5.3; gap G5 — single user,
/// no login). FLAG E1a: additive config section for the seed token ONLY.
#[derive(Debug, Clone, Section)]
pub struct KanbyteAuth {
    /// The seeded bootstrap token (api-parity R4; reviewer N2: sourced from
    /// env or gitignored config ONLY, never committed; `.env.example` and
    /// tests carry fake placeholders only). When set, a request bearing this
    /// exact value authenticates with full scope as the Overseer-Agent
    /// channel; clearing the env var revokes it (it is not stored in the
    /// database, so API revocation does not apply to it).
    #[env("KANBYTE_SEED_TOKEN")]
    pub seed_token: Option<String>,
}

/// herdr tab lifecycle (stub-first adapter per gap G3).
#[derive(Debug, Clone, Section)]
pub struct Herdr {
    /// Path to the herdr binary; defaults to `herdr` on PATH.
    #[env("HERDR_BIN", default = "herdr")]
    pub bin: String,
}

/// The kanbyte.env discovery override (add-file-driven-config D2): `KANBYTE_CONF`
/// — the path of the settings file, winning over the CWD-relative `kanbyte.env`.
/// Production leaves it unset (the CWD rule serves both layouts); tests point
/// each app at a unique scratch file (the hermetic escape hatch). Read by
/// `infra::conf` through the app context — per-app Env, so parallel tests never
/// share a settings file.
#[derive(Debug, Clone, Section)]
pub struct KanbyteConf {
    #[env("KANBYTE_CONF")]
    pub path: Option<String>,
}

/// KanByte runtime tuning (Phase D agent integration; the live-spawn fields
/// land with add-live-agent-spawn).
#[derive(Debug, Clone, Section)]
pub struct Kanbyte {
    /// How long an agent run may stay silent before the supervisor sweep
    /// marks it stalled.
    #[env("HEARTBEAT_TIMEOUT_SECONDS", seconds, default = 300)]
    pub heartbeat_timeout: ExactDuration,

    /// How long a stalled run may remain stalled before automatic recovery
    /// (nudge/retry/regenerate) is attempted.
    #[env("STALL_TIMEOUT_SECONDS", seconds, default = 600)]
    pub stall_timeout: ExactDuration,

    /// Live stage-execution spawn gate (add-live-agent-spawn L5): off (the
    /// default), Go is state machine + event only; on, Go creates the
    /// ticket's owning OpenCode agent session and stage roster — a spawned
    /// agent is real LLM work on this node, so the cost stays explicit.
    #[env("KANBYTE_LIVE_SPAWN", default = false)]
    pub live_spawn: bool,

    /// Whether this node's OpenCode models support high thinking (agent-
    /// integration R2): reviewers run on high when available, otherwise on
    /// the recorded fallback to the best available level.
    #[env("KANBYTE_HIGH_THINKING", default = true)]
    pub high_thinking_available: bool,

    /// The KanByte API base URL embedded in the live-spawn connection header
    /// (add-live-agent-spawn L6) — the endpoint spawned agents work through.
    #[env("KANBYTE_API_BASE", default = "http://127.0.0.1:8000/api")]
    pub api_base_url: String,
}
