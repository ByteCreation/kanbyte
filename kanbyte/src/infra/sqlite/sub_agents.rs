//! Sub-agent persistence: roster sub-agent rows in the `sub_agents` table
//! (agent-integration R2–R4; Phase D-part-3a). FLAG B-3a: the Phase C file list
//! carried `runs.rs` but no `sub_agents.rs` — the table (migration
//! `2026_12_20_120007_create_sub_agents_table`) existed without a repository, so
//! this module is a boundary extension in the same spirit as D-part-1's
//! repository extensions.
//!
//! There is no hard-delete path: archival stamps `archived_at` (agent-integration
//! R4) and archived rows stay queryable; `session_name` is not unique because
//! renames change it (each rename is logged as an event by the application
//! layer).

use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::domain;
use crate::infra::sqlite::mapping;
use crate::models::SubAgent as SubAgentModel;

/// In-memory view of a sub-agent row; the role maps to the domain enum.
#[derive(Clone, Debug)]
pub struct SubAgentView {
    pub db_id: i64,
    pub ticket_reference: String,
    pub role: domain::SubAgentRole,
    /// The sub-agent's identifier — its role display name (the session
    /// identifier of the session-naming format; the agent-chosen name element
    /// dropped out — add-session-naming).
    pub name: String,
    pub session_name: String,
    /// Set on stage-advance archival (agent-integration R4); `None` while live.
    pub archived_at: Option<Timestamp>,
}

fn from_model(row: &SubAgentModel) -> SubAgentView {
    SubAgentView {
        db_id: row.id,
        ticket_reference: row.ticket_reference.clone(),
        role: mapping::role_from_db(row.role),
        name: row.name.clone(),
        session_name: row.session_name.clone(),
        archived_at: row.archived_at,
    }
}

/// Input for [`SubAgentRepository::create`].
#[derive(Clone, Debug)]
pub struct NewSubAgent {
    pub ticket_reference: String,
    pub role: domain::SubAgentRole,
    pub name: String,
    pub session_name: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SubAgentRepository;

impl SubAgentRepository {
    pub async fn create(&self, input: NewSubAgent) -> laravel::Result<SubAgentView> {
        let row = create!(SubAgentModel {
            ticket_reference: input.ticket_reference.clone(),
            role: mapping::role_to_db(input.role),
            name: input.name.clone(),
            session_name: input.session_name.clone(),
        })
        .await?;
        Ok(from_model(&row))
    }

    pub async fn find(&self, db_id: i64) -> laravel::Result<Option<SubAgentView>> {
        Ok(SubAgentModel::find(db_id).await?.as_ref().map(from_model))
    }

    /// All sub-agents of a ticket in spawn order — the owning agent's roster
    /// history, archived rows included.
    pub async fn for_ticket(&self, ticket_reference: &str) -> laravel::Result<Vec<SubAgentView>> {
        let rows = SubAgentModel::query()
            .filter(SubAgentModel::ticket_reference.eq(ticket_reference))
            .order_by(SubAgentModel::id)
            .get()
            .await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// The ticket's not-yet-archived sub-agents in spawn order — what a stage
    /// advance archives (agent-integration R4).
    pub async fn live_for_ticket(&self, ticket_reference: &str) -> laravel::Result<Vec<SubAgentView>> {
        let rows = SubAgentModel::query()
            .filter(SubAgentModel::ticket_reference.eq(ticket_reference))
            .filter(SubAgentModel::archived_at.is_null())
            .order_by(SubAgentModel::id)
            .get()
            .await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// Stamps the archival timestamp (agent-integration R4). Idempotent in
    /// effect: an already-archived row keeps its first archival time.
    pub async fn mark_archived(&self, db_id: i64) -> laravel::Result<SubAgentView> {
        let mut row = SubAgentModel::find_or_fail(db_id).await?;
        if row.archived_at.is_none() {
            update!(row {
                archived_at: Some(Timestamp::from(laravel::now()))
            })
            .await?;
        }
        Ok(from_model(&row))
    }
}
