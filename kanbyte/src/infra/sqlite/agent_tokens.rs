//! Scoped agent token persistence (Phase E-1a; task 5.3): the repository for
//! the `agent_tokens` table (Phase C schema, migration 2026_12_20_120010 —
//! the table existed before this repository; FLAG E1a boundary extension).
//!
//! Secrets hygiene (reviewer N2): no real token value is ever seeded or
//! committed here — the table rows are created only through the application
//! [`TokenService`](crate::application::tokens::TokenService), which mints a
//! cryptographically random value, or from the `KANBYTE_SEED_TOKEN` env var
//! (gitignored config), which is checked by the auth middleware and never
//! stored. Test fixtures use fake placeholder values.

use laravel::db;
use laravel::model::{create, update};

use crate::models::AgentToken as AgentTokenModel;

/// Repository for the scoped-token table. Revocation is a `revoked_at`
/// stamp — tokens are never hard-deleted, so a revoked credential stays
/// auditable like every other kanbyte record.
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentTokenRepository;

impl AgentTokenRepository {
    /// Creates a token row. The caller (the application service) owns value
    /// minting and scope validation; this method only persists.
    pub async fn create(&self, name: &str, token: &str, scopes: Vec<String>) -> laravel::Result<AgentTokenModel> {
        create!(AgentTokenModel {
            name: name.to_string(),
            token: token.to_string(),
            scopes,
        })
        .await
    }

    pub async fn find(&self, db_id: i64) -> laravel::Result<Option<AgentTokenModel>> {
        AgentTokenModel::find(db_id).await
    }

    /// The lookup the auth middleware performs per bearer token.
    pub async fn find_by_token(&self, token: &str) -> laravel::Result<Option<AgentTokenModel>> {
        let row = AgentTokenModel::query()
            .filter(AgentTokenModel::token.eq(token))
            .first()
            .await?;
        Ok(row)
    }

    pub async fn all(&self) -> laravel::Result<Vec<AgentTokenModel>> {
        AgentTokenModel::query().order_by(AgentTokenModel::id).get().await
    }

    /// Stamps `revoked_at` (idempotent: an already-revoked token keeps its
    /// first revocation time — a retried revocation never rewrites history).
    pub async fn revoke(&self, db_id: i64) -> laravel::Result<AgentTokenModel> {
        db::transaction(async |_| {
            let mut row = AgentTokenModel::query()
                .filter(AgentTokenModel::id.eq(db_id))
                .first_or_fail()
                .await?;
            if row.revoked_at.is_none() {
                update!(row {
                    revoked_at: Some(laravel::now())
                })
                .await?;
            }
            Ok(row)
        })
        .await
    }
}
