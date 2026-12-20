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

/// KanByte runtime tuning (Phase D agent integration; placeholders now).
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
}
