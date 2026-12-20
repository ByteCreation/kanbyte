//! Dependency persistence: [`DependencyGraph`] implements
//! `domain::Dependency` over rows in the `dependencies` table;
//! [`DependencyRepository`] is the async write/read path.
//!
//! A dependency gates a todo on a prerequisite that is either another todo or
//! a ticket by reference (artifacts-and-todos R5). The repository enforces
//! the target shape — exactly one target column populated per
//! `target_kind` — because the schema carries no check constraint; the
//! unique index on the full edge tuple makes `link` idempotent.

use laravel::model::create;

use crate::domain::{self, DependencyTarget, TodoId};
use crate::infra::sqlite::mapping;
use crate::models::{Dependency as DependencyModel, DependencyTargetKind};

/// In-memory graph of dependency edges; implements `domain::Dependency` so
/// the domain's fail-closed gating resolution applies to persisted graphs.
#[derive(Clone, Debug, Default)]
pub struct DependencyGraph {
    pub links: Vec<(TodoId, DependencyTarget)>,
}

impl domain::Dependency for DependencyGraph {
    fn link(&mut self, blocked: TodoId, prerequisite: DependencyTarget) {
        self.links.push((blocked, prerequisite));
    }

    fn prerequisites(&self, todo: &TodoId) -> Vec<DependencyTarget> {
        self.links
            .iter()
            .filter(|(blocked, _)| blocked == todo)
            .map(|(_, prerequisite)| prerequisite.clone())
            .collect()
    }

    fn dependents(&self, todo: &TodoId) -> Vec<TodoId> {
        self.links
            .iter()
            .filter(|(_, prerequisite)| match prerequisite {
                DependencyTarget::Todo(target) => target == todo,
                DependencyTarget::Ticket(_) => false,
            })
            .map(|(blocked, _)| blocked.clone())
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DependencyRepository;

impl DependencyRepository {
    /// Records a dependency edge. Idempotent: re-linking an existing edge is
    /// a no-op. The target shape (one populated target column per kind) is
    /// enforced here, at the repository boundary.
    pub async fn link(&self, blocked: &TodoId, target: DependencyTarget) -> laravel::Result<()> {
        let (target_kind, target_todo_id, target_ticket_reference) = mapping::dependency_target_to_columns(&target);
        let candidates = DependencyModel::query()
            .filter(DependencyModel::blocked_todo_id.eq(blocked.as_str()))
            .filter(DependencyModel::target_kind.eq(target_kind))
            .get()
            .await?;
        let existing = candidates.iter().any(|row| match &target {
            DependencyTarget::Todo(id) => row.target_todo_id.as_deref() == Some(id.as_str()),
            DependencyTarget::Ticket(reference) => row.target_ticket_reference.as_deref() == Some(reference.as_str()),
        });
        if !existing {
            create!(DependencyModel {
                blocked_todo_id: blocked.as_str().to_string(),
                target_kind,
                target_todo_id,
                target_ticket_reference,
            })
            .await?;
        }
        Ok(())
    }

    /// The full dependency graph in row order, for trait-based gating.
    pub async fn graph(&self) -> laravel::Result<DependencyGraph> {
        let rows = DependencyModel::query().order_by(DependencyModel::id).get().await?;
        Ok(DependencyGraph {
            links: rows
                .iter()
                .map(|row| {
                    let target = match row.target_kind {
                        DependencyTargetKind::Todo => {
                            DependencyTarget::Todo(TodoId::new(row.target_todo_id.clone().unwrap_or_default()))
                        }
                        DependencyTargetKind::Ticket => {
                            DependencyTarget::Ticket(row.target_ticket_reference.clone().unwrap_or_default())
                        }
                    };
                    (TodoId::new(row.blocked_todo_id.clone()), target)
                })
                .collect(),
        })
    }

    /// Direct prerequisites of `todo` from the DB.
    pub async fn prerequisites(&self, todo: &TodoId) -> laravel::Result<Vec<DependencyTarget>> {
        Ok(domain::Dependency::prerequisites(&self.graph().await?, todo))
    }

    /// Direct dependents of `todo` from the DB.
    pub async fn dependents(&self, todo: &TodoId) -> laravel::Result<Vec<TodoId>> {
        Ok(domain::Dependency::dependents(&self.graph().await?, todo))
    }
}
