use laravel::Enum;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Todo lifecycle status (DB column form; maps to `domain::TodoStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum TodoStatus {
    Future,
    InProgress,
    Complete,
    Paused,
    RecordOnly,
}

#[model]
pub struct Todo {
    pub id: i64,
    /// Globally unique, never-reused identifier (design decision 6). Minted at
    /// construction and guarded by the unique index; todos are never
    /// hard-deleted, so a retired id's row persists and reuse is blocked.
    pub todo_id: String,
    #[default]
    pub status: TodoStatus,
    pub assigned_agent: Option<String>,
    /// The todo's own content (add-todo-creation D1; migration
    /// `2026_12_21_120000`): the builder-generated task text, or the blocker
    /// note recorded mid-flight. Nullable — a todo can be minted and refined;
    /// the card renders whatever is present. NOT an artifact version: a
    /// description edit never forks the artifact version.
    pub description: Option<String>,
    pub artifact_id: i64,
    /// Rework lineage (artifacts-and-todos R7; FLAG — additive column from
    /// migration `2026_12_20_120011`): the never-reused id of the record-only
    /// finding todo (review gap / failed test) that caused this todo's rework
    /// ticket to exist. `None` for todos carrying no rework lineage. Keyed on
    /// the `todo_id` string, never the row id (todos are never hard-deleted).
    pub lineage_todo_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Factory for todos. `todo_id` is minted as a ULID per row: the repository
/// mints sequential `todo-{n}` ids for real rows, and ULIDs guarantee factory
/// rows can never collide with a minted id (never-reuse, design decision 6).
#[factory(Todo)]
pub struct TodoFactory;

impl TodoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Todo> {
        create!(Todo {
            todo_id: laravel::str::ulid().to_string(),
            status: TodoStatus::Future,
            assigned_agent: None,
            artifact_id: fake.number(1..=1_000_000),
        })
    }
}
