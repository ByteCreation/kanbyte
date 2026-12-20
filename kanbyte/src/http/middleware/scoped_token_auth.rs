//! Scoped-token auth (Phase E-1a; task 5.3; api-parity R4; gap G5).
//!
//! The actor-attribution design (FLAG E1a — documented decision):
//!
//! - **No bearer token ⇒ [`Actor::HumanUi`].** kanbyte is a single-user app
//!   with no login (gap G5 — network-level security only); the Web UI is a
//!   thin client over the same parity endpoints (design decision 9), so its
//!   requests carry no token and are attributed to the human-UI channel.
//! - **Valid bearer token ⇒ the token's agent identity.** The actor channel
//!   comes from the token's reserved channel declaration (`actor:overseer-
//!   agent` / `actor:kanbyte-agent`; no declaration ⇒ KanByte agent — see
//!   [`Scope`](crate::application::tokens::Scope)). The seeded config token
//!   (`KANBYTE_SEED_TOKEN`, env/gitignored config only — reviewer N2) is
//!   checked against the request bearer value: it authenticates with full
//!   scope as the Overseer-Agent channel and is never stored in the
//!   database.
//! - **Invalid or revoked token ⇒ 401.** **Insufficient scope ⇒ 403**
//!   (`require_scope` per route; the HumanUi channel carries every scope —
//!   there is no login to scope, and no privileged human-only PATH exists:
//!   both channels traverse the same endpoints and services).
//!
//! The **parity invariant** (api-parity R2/R4): the same action via the UI
//! path (no token) and via the agent API path (token) hits the same route,
//! the same handler, and the same service — the ONLY difference is the actor
//! channel recorded on the events, which travels with the request from this
//! middleware into every service call.
//!
//! The middleware runs only on the API route group (attached in
//! `src/routes/api.rs`), so the web/Inertia group is untouched.
//!
//! The resolved auth travels in the request context (hidden — it is an
//! internal value, not log material) under [`ACTOR_CONTEXT_KEY`]; handlers
//! read it through [`authenticated_actor`].

use laravel::context;
use laravel::http::{Next, Request, Response, middleware};
use serde::{Deserialize, Serialize};

use crate::application::tokens::Scope;
use crate::config::services::KanbyteAuth;
use crate::domain::Actor;
use crate::infra::sqlite::agent_tokens::AgentTokenRepository;

/// The request-context key carrying the resolved [`StoredAuth`].
const ACTOR_CONTEXT_KEY: &str = "kanbyte.actor";

/// The resolved caller of an API request. Context values are serialized, so
/// the actor travels as its channel string (`Actor::as_str`) and is parsed
/// back through [`actor_from_channel`].
#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredAuth {
    actor: String,
    scopes: Vec<String>,
}

/// Parses an actor channel string back to the domain enum (the inverse of
/// [`Actor::as_str`]; `None` for unknown channels).
fn actor_from_channel(channel: &str) -> Option<Actor> {
    match channel {
        "human-UI" => Some(Actor::HumanUi),
        "Overseer-Agent" => Some(Actor::OverseerAgent),
        "KanByte agent" => Some(Actor::KanByteAgent),
        "auto" => Some(Actor::Auto),
        _ => None,
    }
}

/// The actor channel of the current API request — what every handler passes
/// to its service calls. 401 when the request carries no resolved auth
/// (defensive: the group middleware always resolves one).
pub fn authenticated_actor() -> laravel::Result<Actor> {
    let stored: Option<StoredAuth> = context::get_hidden(ACTOR_CONTEXT_KEY);
    stored
        .and_then(|auth| actor_from_channel(&auth.actor))
        .ok_or_else(|| laravel::abort_with(401, "the request is not authenticated"))
}

/// Resolves the caller of every API-group request and attaches it to the
/// request context: no token ⇒ HumanUi (G5); valid token ⇒ its agent
/// channel; invalid/revoked token ⇒ 401.
#[middleware]
pub async fn authenticate_scoped_token(request: Request, next: Next) -> laravel::Result<Response> {
    let auth = match request.bearer_token() {
        None => StoredAuth {
            actor: Actor::HumanUi.as_str().to_string(),
            scopes: Vec::new(),
        },
        Some(token) => {
            // The seeded bootstrap credential (env/gitignored config only —
            // N2): full scope, Overseer-Agent channel, never stored.
            let seed = laravel::config()
                .section::<KanbyteAuth>()
                .seed_token
                .clone()
                .filter(|seed| !seed.trim().is_empty());
            if seed.as_deref() == Some(token) {
                StoredAuth {
                    actor: Actor::OverseerAgent.as_str().to_string(),
                    scopes: vec![Scope::WILDCARD.to_string()],
                }
            } else if let Some(row) = AgentTokenRepository.find_by_token(token).await? {
                if row.revoked_at.is_some() {
                    return Err(laravel::abort_with(401, "the token is revoked"));
                }
                StoredAuth {
                    actor: Scope::actor_channel(&row.scopes.0).as_str().to_string(),
                    scopes: row.scopes.0.clone(),
                }
            } else {
                return Err(laravel::abort_with(401, "the token is invalid"));
            }
        }
    };

    context::add_hidden(ACTOR_CONTEXT_KEY, auth);

    Ok(next.run(request).await)
}

/// Requires one resource scope on a route (attached per route in
/// `src/routes/api.rs`). The HumanUi channel carries every scope (G5: no
/// login, no scoping — and no privileged human-only path: the UI traverses
/// these same endpoints); a token channel needs the scope (or the wildcard).
#[middleware]
pub async fn require_scope(request: Request, next: Next, scope: Scope) -> laravel::Result<Response> {
    let stored: Option<StoredAuth> = context::get_hidden(ACTOR_CONTEXT_KEY);
    let auth = stored.ok_or_else(|| laravel::abort_with(401, "the request is not authenticated"))?;

    if actor_from_channel(&auth.actor) != Some(Actor::HumanUi) && !Scope::granted_by(&auth.scopes, scope) {
        return Err(laravel::abort_with(
            403,
            format!("the token lacks the {} scope", scope.as_str()),
        ));
    }

    Ok(next.run(request).await)
}
