//! Scoped-token service + scope model (Phase E-1a; task 5.3; api-parity R4).
//!
//! FLAG E1a: additive application module — no Phase D service covered token
//! issuance/revocation/listing, and the HTTP handlers must not reach the
//! repository directly (decision 13).
//!
//! The scope model lives here (not in `src/http/`) so both consumers share
//! one vocabulary: the auth middleware checks scopes per route, and this
//! service validates them at issuance. The `agent_tokens` schema (Phase C)
//! stores scopes as a JSON string array; the reserved entries below extend
//! that array without a migration:
//!
//! - **Resource scopes** grant endpoint groups: `tickets:read`,
//!   `tickets:write`, `pipeline:trigger`, `todos:read`, `todos:write`,
//!   `tokens:admin`, `prompts:read`, `prompts:write`, `runs:write`. The
//!   wildcard `*` grants every resource scope. (`prompts:read`,
//!   `prompts:write`, and `runs:write` are additive — Phase E-1b: the
//!   stage-prompt reads and the agent heartbeat endpoint; add-stage-prompt-
//!   files: the stage-prompt writes.)
//! - **Channel declarations** attribute the token's actor channel (the
//!   schema has no actor column): `actor:overseer-agent` ⇒
//!   [`Actor::OverseerAgent`], `actor:kanbyte-agent` ⇒
//!   [`Actor::KanByteAgent`]. A token declaring no channel defaults to the
//!   Kanbyte-agent channel (the Kanbyte agent is the primary API consumer;
//!   the Overseer declares its channel explicitly).
//!
//! Secrets hygiene (reviewer N2): issuance mints the value with the
//! operating system's cryptographically secure RNG (`laravel::str::random`)
//! and returns it exactly once — the list endpoint never re-surfaces values.
//! The seeded bootstrap token (`KANBYTE_SEED_TOKEN` env/gitignored config)
//! is checked by the auth middleware and is NOT stored here.

use crate::domain::Actor;
use crate::infra::sqlite::agent_tokens::AgentTokenRepository;
use crate::models::AgentToken as AgentTokenModel;

/// The scope vocabulary a token can carry (api-parity R4: tokens grant the
/// same resources the UI uses; there is no privileged human-only path).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Read ticket state: list/get, board, history timeline.
    TicketsRead,
    /// Mutate ticket state: create/update/soft-delete/restore, green light,
    /// the review-prompt channel.
    TicketsWrite,
    /// Chain triggers: create-spec, create-tasks, go, brief-restart.
    PipelineTrigger,
    /// Read todos.
    TodosRead,
    /// Mutate todos: create, update-status, update-description, pause,
    /// resume, send-message.
    TodosWrite,
    /// Issue, revoke, and list tokens.
    TokensAdmin,
    /// Read stage prompts: the resolved content + source (`project`/
    /// `default`) per stage (add-stage-prompt-files — the project file over
    /// the embedded stock).
    PromptsRead,
    /// Write stage prompts: PUT a stage's project prompt file and
    /// restore-default (add-stage-prompt-files — the writes touch the
    /// project's committed files).
    PromptsWrite,
    /// Write agent-run state: the heartbeat endpoint (agent-integration R6).
    RunsWrite,
    /// Read the settings surface: every registry item with its effective
    /// value, source, and validation (add-settings-page D2).
    SettingsRead,
    /// Write settings overrides: PUT/DELETE on the settings endpoints
    /// (add-settings-page — secret keys stay env-only, D5).
    SettingsWrite,
    /// Read the agent registry: the available-agents pool and every entry
    /// (add-agent-registry D1 — `GET /api/agents`).
    AgentsRead,
    /// Write the agent registry: create/update/remove entries
    /// (add-agent-registry D1 — `POST /api/agents`,
    /// `PATCH`/`DELETE /api/agents/{name}`).
    AgentsWrite,
}

impl Scope {
    /// Grants every resource scope (issuance may carry it; the middleware
    /// treats it as a full grant).
    pub const WILDCARD: &'static str = "*";
    /// Reserved channel declaration: the token acts as the Overseer Agent.
    pub const ACTOR_OVERSEER_AGENT: &'static str = "actor:overseer-agent";
    /// Reserved channel declaration: the token acts as a Kanbyte agent.
    pub const ACTOR_KANBYTE_AGENT: &'static str = "actor:kanbyte-agent";

    /// Every resource scope.
    pub const ALL: [Scope; 13] = [
        Scope::TicketsRead,
        Scope::TicketsWrite,
        Scope::PipelineTrigger,
        Scope::TodosRead,
        Scope::TodosWrite,
        Scope::TokensAdmin,
        Scope::PromptsRead,
        Scope::PromptsWrite,
        Scope::RunsWrite,
        Scope::SettingsRead,
        Scope::SettingsWrite,
        Scope::AgentsRead,
        Scope::AgentsWrite,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Scope::TicketsRead => "tickets:read",
            Scope::TicketsWrite => "tickets:write",
            Scope::PipelineTrigger => "pipeline:trigger",
            Scope::TodosRead => "todos:read",
            Scope::TodosWrite => "todos:write",
            Scope::TokensAdmin => "tokens:admin",
            Scope::PromptsRead => "prompts:read",
            Scope::PromptsWrite => "prompts:write",
            Scope::RunsWrite => "runs:write",
            Scope::SettingsRead => "settings:read",
            Scope::SettingsWrite => "settings:write",
            Scope::AgentsRead => "agents:read",
            Scope::AgentsWrite => "agents:write",
        }
    }

    /// Parses a resource scope's stored string; `None` for wildcards and
    /// channel declarations (which are not resource scopes).
    pub fn parse(value: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|scope| scope.as_str() == value)
    }

    /// Whether `value` is a valid scopes-array entry: a resource scope, the
    /// wildcard, or a channel declaration.
    pub fn is_valid_entry(value: &str) -> bool {
        value == Scope::WILDCARD
            || value == Scope::ACTOR_OVERSEER_AGENT
            || value == Scope::ACTOR_KANBYTE_AGENT
            || Scope::parse(value).is_some()
    }

    /// Whether a token's raw scope entries grant `scope` (the wildcard
    /// grants everything).
    pub fn granted_by(scopes: &[String], scope: Scope) -> bool {
        scopes
            .iter()
            .any(|entry| entry == Scope::WILDCARD || entry == scope.as_str())
    }

    /// The actor channel a token's scopes declare (reserved channel entries;
    /// no declaration ⇒ the Kanbyte-agent default — see the module docs).
    pub fn actor_channel(scopes: &[String]) -> Actor {
        if scopes.iter().any(|entry| entry == Scope::ACTOR_OVERSEER_AGENT) {
            Actor::OverseerAgent
        } else {
            Actor::KanByteAgent
        }
    }
}

/// The scoped-token service: issuance (value minting + scope validation),
/// listing, and revocation. Revocation stamps `revoked_at` (idempotent);
/// revoked tokens authenticate as invalid (401) from then on.
#[derive(Clone, Copy, Debug, Default)]
pub struct TokenService {
    tokens: AgentTokenRepository,
}

impl TokenService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Issues a scoped token: every scope entry must be a valid entry
    /// (422 otherwise — a typo'd scope would otherwise mint a silently
    /// useless token), the value is minted with the OS CSPRNG, and the row
    /// is created. The returned model carries the value — the ONLY response
    /// that ever shows it.
    pub async fn issue(&self, name: &str, scopes: Vec<String>) -> laravel::Result<AgentTokenModel> {
        for scope in &scopes {
            if !Scope::is_valid_entry(scope) {
                return Err(laravel::abort_with(
                    422,
                    format!(
                        "unknown scope {scope} — valid entries: the resource scopes, \"*\", and the actor channel declarations"
                    ),
                ));
            }
        }
        let token = laravel::str::random(40);
        self.tokens.create(name, &token, scopes).await
    }

    /// Every token row, oldest first. Callers must not surface `token`
    /// values from this list (the value is shown once, at issuance).
    pub async fn list(&self) -> laravel::Result<Vec<AgentTokenModel>> {
        self.tokens.all().await
    }

    /// Revokes a token (404 when it does not exist); idempotent on an
    /// already-revoked token (the first revocation time is kept).
    pub async fn revoke(&self, db_id: i64) -> laravel::Result<AgentTokenModel> {
        self.tokens.revoke(db_id).await
    }
}
