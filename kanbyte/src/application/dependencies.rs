//! Dependency gating resolver (task 4.4; D4): execution-order gating over the
//! Phase C [`DependencyRepository`] using the domain `Dependency` trait's
//! fail-closed resolution (artifacts-and-todos R5).
//!
//! Edges are todo→todo within one ticket and todo/test→ticket; a todo is
//! BLOCKED until every prerequisite is satisfied (a todo prerequisite is
//! `Complete`, a ticket prerequisite `Closed` or `Done`). Resolution is pure:
//! the resolver hands the domain trait a live [`DependencyStatuses`] snapshot
//! and the trait's fail-closed rule applies — a prerequisite whose status is
//! unknown counts as unsatisfied, so nothing is ever released on missing
//! information.
//!
//! No events are emitted for dependency operations: history-and-event-log R1
//! does not enumerate dependency edges as a captured category — edges are
//! current state, and gating is resolved on demand.

use crate::domain::{Dependency as DependencyTrait, DependencyStatuses, DependencyTarget, TodoId};
use crate::infra::sqlite::artifacts::ArtifactRepository;
use crate::infra::sqlite::dependencies::DependencyRepository;
use crate::infra::sqlite::tickets::TicketRepository;
use crate::infra::sqlite::todos::TodoRepository;

#[derive(Clone, Copy, Debug, Default)]
pub struct DependencyResolver {
    dependencies: DependencyRepository,
    artifacts: ArtifactRepository,
    todos: TodoRepository,
    tickets: TicketRepository,
}

impl DependencyResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a dependency edge (idempotent: re-linking an existing edge is a
    /// no-op). todo→todo edges must stay within one ticket (R5); todo/test→
    /// ticket edges are unrestricted.
    pub async fn link(&self, blocked: &TodoId, target: DependencyTarget) -> laravel::Result<()> {
        if let DependencyTarget::Todo(prerequisite) = &target {
            self.require_same_ticket(blocked, prerequisite).await?;
        }
        self.dependencies.link(blocked, target).await
    }

    /// True when `todo` must not execute yet: any prerequisite unsatisfied in
    /// the live status snapshot (fail-closed, domain trait).
    pub async fn is_blocked(&self, todo: &TodoId) -> laravel::Result<bool> {
        let graph = self.dependencies.graph().await?;
        let statuses = self.statuses().await?;
        Ok(DependencyTrait::is_blocked(&graph, todo, &statuses))
    }

    /// Direct prerequisites of `todo` from the persisted graph.
    pub async fn prerequisites(&self, todo: &TodoId) -> laravel::Result<Vec<DependencyTarget>> {
        self.dependencies.prerequisites(todo).await
    }

    /// Direct dependents of `todo`: the todos gated on it.
    pub async fn dependents(&self, todo: &TodoId) -> laravel::Result<Vec<TodoId>> {
        self.dependencies.dependents(todo).await
    }

    /// Live snapshot for gating resolution: every todo and ticket status in
    /// the database. Prerequisites that are unknown stay absent from the
    /// snapshot, and the domain resolver treats absence as unsatisfied.
    pub async fn statuses(&self) -> laravel::Result<DependencyStatuses> {
        let mut snapshot = DependencyStatuses::default();
        for todo in self.todos.all().await? {
            snapshot.todos.insert(todo.id.clone(), todo.status);
        }
        for ticket in self.tickets.all().await? {
            snapshot.tickets.insert(ticket.reference.clone(), ticket.status);
        }
        Ok(snapshot)
    }

    /// todo→todo edges gate execution within one ticket (R5): both todos must
    /// exist and share a ticket. Cross-ticket or unknown todos are rejected
    /// rather than silently stored.
    async fn require_same_ticket(&self, blocked: &TodoId, prerequisite: &TodoId) -> laravel::Result<()> {
        let blocked_ticket = self.ticket_of(blocked).await?;
        let prerequisite_ticket = self.ticket_of(prerequisite).await?;
        if blocked_ticket != prerequisite_ticket {
            return Err(laravel::abort_with(
                422,
                "todo-to-todo dependencies must stay within one ticket",
            ));
        }
        Ok(())
    }

    async fn ticket_of(&self, todo: &TodoId) -> laravel::Result<String> {
        let todo = self
            .todos
            .find_by_todo_id(todo.as_str())
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("todo {} does not exist", todo)))?;
        let artifact = self
            .artifacts
            .find(todo.artifact_id)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("artifact {} is missing", todo.artifact_id)))?;
        Ok(artifact.ticket_reference)
    }
}
