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
