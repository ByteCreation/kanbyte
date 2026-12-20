//! Todo persistence: [`TodoView`] implements `domain::Todo` over rows in the
//! `todos` table; [`TodoRepository`] is the async write/read path.
//!
//! Todo ids are globally unique and never re-used (design decision 6;
//! artifacts-and-todos R2): the repository mints `todo-{n}` inside a
//! transaction (`n` = max row id + 1) and todos are never hard-deleted, so a
//! retired id's row persists and the unique index blocks any re-issue. The
//! model factory mints ULIDs instead, so seeded rows can never collide with
//! repository-minted ids.

use laravel::db;
use laravel::model::{create, update};

use crate::domain::{self, TodoId};
use crate::infra::sqlite::mapping;
use crate::models::Todo as TodoModel;

/// In-memory view of a todo row; implements `domain::Todo`.
#[derive(Clone, Debug)]
pub struct TodoView {
    pub db_id: i64,
    pub id: TodoId,
    pub status: domain::TodoStatus,
    pub assigned_agent: Option<String>,
    pub artifact_id: i64,
    /// Rework lineage (artifacts-and-todos R7): the finding todo id this todo
    /// traces back to, when it was created on a rework ticket.
    pub lineage_todo_id: Option<String>,
}

impl domain::Todo for TodoView {
    fn id(&self) -> &TodoId {
        &self.id
    }

    fn status(&self) -> domain::TodoStatus {
        self.status
    }

    fn set_status(&mut self, status: domain::TodoStatus) {
        self.status = status;
    }

    fn assigned_agent(&self) -> Option<&str> {
        self.assigned_agent.as_deref()
    }

    fn assign_agent(&mut self, agent: impl AsRef<str>) {
        self.assigned_agent = Some(agent.as_ref().to_string());
    }
}

fn from_model(row: &TodoModel) -> TodoView {
    TodoView {
        db_id: row.id,
        id: TodoId::new(row.todo_id.clone()),
        status: mapping::todo_status_from_db(row.status),
        assigned_agent: row.assigned_agent.clone(),
        artifact_id: row.artifact_id,
        lineage_todo_id: row.lineage_todo_id.clone(),
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TodoRepository;

impl TodoRepository {
    /// Creates a todo on an artifact, minting its never-reused `todo-{n}` id
    /// inside a transaction.
    pub async fn create(&self, artifact_db_id: i64) -> laravel::Result<TodoView> {
        self.create_with_lineage(artifact_db_id, None).await
    }

    /// Creates a todo with optional rework lineage (artifacts-and-todos R7):
    /// `lineage_todo_id` points at the finding todo (record-only review gap /
    /// failed test) that caused this todo's rework ticket to exist. Lineage is
    /// a plain pointer — NOT a dependency edge: it carries no gating
    /// semantics, so a record-only finding (which can never complete) never
    /// deadlocks the rework todo, and cross-ticket lineage (finding on the
    /// source ticket, todo on the new rework ticket) is expressible.
    pub async fn create_with_lineage(
        &self,
        artifact_db_id: i64,
        lineage_todo_id: Option<&str>,
    ) -> laravel::Result<TodoView> {
        db::transaction(async |_| {
            let next = TodoModel::query().max(TodoModel::id).await?.unwrap_or(0) + 1;
            let row = create!(TodoModel {
                todo_id: format!("todo-{next}"),
                artifact_id: artifact_db_id,
                lineage_todo_id: lineage_todo_id.map(str::to_string),
            })
            .await?;
            Ok(from_model(&row))
        })
        .await
    }

    pub async fn find(&self, db_id: i64) -> laravel::Result<Option<TodoView>> {
        Ok(TodoModel::find(db_id).await?.as_ref().map(from_model))
    }

    pub async fn find_by_todo_id(&self, todo_id: &str) -> laravel::Result<Option<TodoView>> {
        let row = TodoModel::query()
            .filter(TodoModel::todo_id.eq(todo_id))
            .first()
            .await?;
        Ok(row.as_ref().map(from_model))
    }

    pub async fn all(&self) -> laravel::Result<Vec<TodoView>> {
        let rows = TodoModel::query().order_by(TodoModel::id).get().await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// Persists a status transition (artifacts-and-todos R3). The
    /// `todo_status_changed` event is a service concern (Phase D).
    pub async fn set_status(&self, todo_id: &str, status: domain::TodoStatus) -> laravel::Result<TodoView> {
        let mut row = TodoModel::query()
            .filter(TodoModel::todo_id.eq(todo_id))
            .first_or_fail()
            .await?;
        update!(row {
            status: mapping::todo_status_to_db(status)
        })
        .await?;
        Ok(from_model(&row))
    }

    /// Persists the assigned agent (artifacts-and-todos R4).
    pub async fn assign_agent(&self, todo_id: &str, agent: &str) -> laravel::Result<TodoView> {
        let mut row = TodoModel::query()
            .filter(TodoModel::todo_id.eq(todo_id))
            .first_or_fail()
            .await?;
        update!(row {
            assigned_agent: Some(agent.to_string())
        })
        .await?;
        Ok(from_model(&row))
    }
}
