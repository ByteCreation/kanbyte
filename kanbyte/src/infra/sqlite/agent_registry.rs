//! Agent registry adapter (add-agent-registry D1/D2): implements the domain
//! [`AgentRepository`] trait against the `agents` table (migration
//! 2026_12_22_120000).
//!
//! The adapter implements the domain trait only — dependency direction never
//! inverts (decision 13). The unique-name rule (D2) is enforced twice: the
//! pre-insert check gives the clean domain error, and the table's unique index
//! on `name` is the race backstop (a concurrent insert maps to the same
//! [`AgentRepositoryError::DuplicateName`]).

use laravel::db;
use laravel::model::{create, update};

use crate::domain::{AgentRegistryEntry, AgentRepository, AgentRepositoryError};
use crate::models::Agent as AgentModel;

fn fail(error: laravel::Error) -> AgentRepositoryError {
    AgentRepositoryError::Failed(error.to_string())
}

fn to_entry(row: &AgentModel) -> AgentRegistryEntry {
    AgentRegistryEntry {
        name: row.name.clone(),
        role: row.role.clone(),
        model: row.model.clone(),
        icon: row.icon.clone(),
        enabled: row.enabled,
    }
}

/// The sqlite agent registry. `name` carries the unique index, so the
/// pre-insert check + the index together enforce the unique-name rule (D2).
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteAgentRepository;

impl AgentRepository for SqliteAgentRepository {
    async fn list(&self) -> Result<Vec<AgentRegistryEntry>, AgentRepositoryError> {
        let rows = AgentModel::query()
            .order_by(AgentModel::name)
            .get()
            .await
            .map_err(fail)?;
        Ok(rows.iter().map(to_entry).collect())
    }

    async fn list_enabled(&self) -> Result<Vec<AgentRegistryEntry>, AgentRepositoryError> {
        let rows = AgentModel::query()
            .filter(AgentModel::enabled.eq(true))
            .order_by(AgentModel::name)
            .get()
            .await
            .map_err(fail)?;
        Ok(rows.iter().map(to_entry).collect())
    }

    async fn get(&self, name: &str) -> Result<Option<AgentRegistryEntry>, AgentRepositoryError> {
        let row = AgentModel::query()
            .filter(AgentModel::name.eq(name))
            .first()
            .await
            .map_err(fail)?;
        Ok(row.as_ref().map(to_entry))
    }

    async fn create(&self, entry: &AgentRegistryEntry) -> Result<AgentRegistryEntry, AgentRepositoryError> {
        // The pre-insert check gives the clean domain error for the common
        // case; the unique index catches the race (mapped in `fail`).
        if AgentModel::query()
            .filter(AgentModel::name.eq(&entry.name))
            .count()
            .await
            .map_err(fail)?
            > 0
        {
            return Err(AgentRepositoryError::DuplicateName(entry.name.clone()));
        }
        let row = create!(AgentModel {
            name: entry.name.clone(),
            role: entry.role.clone(),
            model: entry.model.clone(),
            icon: entry.icon.clone(),
            enabled: entry.enabled,
        })
        .await
        .map_err(|error| {
            // The unique index is the race backstop for the pre-insert check:
            // a concurrent duplicate insert surfaces the same domain error.
            if db::is_unique_violation(&error) {
                AgentRepositoryError::DuplicateName(entry.name.clone())
            } else {
                fail(error)
            }
        })?;
        Ok(to_entry(&row))
    }

    async fn update(
        &self,
        name: &str,
        entry: &AgentRegistryEntry,
    ) -> Result<Option<AgentRegistryEntry>, AgentRepositoryError> {
        // An unknown name reads as `Ok(None)` (the trait's contract — the 404
        // mapping is the HTTP layer's), not a storage error.
        let Some(mut row) = AgentModel::query()
            .filter(AgentModel::name.eq(name))
            .first()
            .await
            .map_err(fail)?
        else {
            return Ok(None);
        };
        update!(row {
            role: entry.role.clone(),
            model: entry.model.clone(),
            icon: entry.icon.clone(),
            enabled: entry.enabled,
        })
        .await
        .map_err(fail)?;
        Ok(Some(to_entry(&row)))
    }

    async fn remove(&self, name: &str) -> Result<bool, AgentRepositoryError> {
        // Hard delete — the registry is configuration, not ticket state (D2):
        // an assignment naming a removed agent degrades to the documented
        // fallback, and `tickets.assigned_agent` carries no FK (D3).
        let removed = AgentModel::query()
            .filter(AgentModel::name.eq(name))
            .delete()
            .await
            .map_err(fail)?;
        Ok(removed > 0)
    }
}
