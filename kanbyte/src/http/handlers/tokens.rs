//! Scoped-token handlers (Phase E-1a; task 5.3; api-parity R4): issuance,
//! listing, and revocation. Bootstrap: the seeded config token
//! (`KANBYTE_SEED_TOKEN`, env/gitignored config only — reviewer N2) or the
//! HumanUi channel (no token — G5) carries the `tokens:admin` reach to
//! issue the first properly scoped tokens; thereafter tokens administer
//! tokens.
//!
//! Secrets hygiene (N2): the token value is shown exactly once — in the
//! issuance response. The list endpoint never re-surfaces values; test
//! fixtures and `.env` carry fake placeholders only.

use laravel::http::Created;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::tokens::TokenService;
use crate::models::AgentToken as AgentTokenModel;

/// Token issuance input: the agent identity (name) + the scope entries
/// (resource scopes, the wildcard `*`, and/or the reserved channel
/// declarations — [`Scope`](crate::application::tokens::Scope) validates
/// every entry at issuance).
#[laravel::input]
#[validate(anyone)]
pub struct IssueToken {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required)]
    pub scopes: Vec<String>,
}

/// The token resource WITHOUT the secret value (list/revoke responses).
fn token_json(row: &AgentTokenModel) -> Value {
    json!({
        "id": row.id,
        "name": row.name,
        "scopes": row.scopes.0,
        "created_at": row.created_at.to_string(),
        "revoked_at": row.revoked_at.map(|revoked| revoked.to_string()),
    })
}

/// `GET /api/tokens` — every issued token (value-free).
pub async fn index() -> laravel::Result<Json<Value>> {
    let tokens = TokenService::new().list().await?;
    Ok(Json(json!({
        "tokens": tokens.iter().map(token_json).collect::<Vec<_>>(),
    })))
}

/// `POST /api/tokens` — issues a scoped token. The response is the ONLY
/// place the value is ever shown (201).
pub async fn store(Valid(input): Valid<IssueToken>) -> laravel::Result<Created<Value>> {
    let token = TokenService::new().issue(&input.name, input.scopes).await?;
    let mut body = token_json(&token);
    // Shown once, at issuance — never by the list endpoint.
    body["token"] = json!(token.token);
    Ok(Created(json!({ "token": body })))
}

/// `DELETE /api/tokens/{id}` — revokes a token (idempotent; the first
/// revocation time is kept). Revoked tokens authenticate as invalid (401).
pub async fn revoke(Params(id): Params<i64>) -> laravel::Result<Json<Value>> {
    let token = TokenService::new().revoke(id).await?;
    Ok(Json(json!({ "token": token_json(&token) })))
}
