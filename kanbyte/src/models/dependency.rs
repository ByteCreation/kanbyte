use laravel::Enum;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// What a todo waits on (DB column form; maps to `domain::DependencyTarget`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum DependencyTargetKind {
    Todo,
    Ticket,
}

#[model]
pub struct Dependency {
    pub id: i64,
    /// The todo that may not execute until the prerequisite is satisfied.
    pub blocked_todo_id: String,
    pub target_kind: DependencyTargetKind,
    /// Exactly one target column is populated, per `target_kind`: a todo
    /// prerequisite sets `target_todo_id`, a ticket prerequisite sets
    /// `target_ticket_reference`.
    pub target_todo_id: Option<String>,
    pub target_ticket_reference: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Dependency)]
pub struct DependencyFactory;

impl DependencyFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Dependency> {
        create!(Dependency {
            blocked_todo_id: laravel::str::ulid().to_string(),
            target_kind: DependencyTargetKind::Todo,
            target_todo_id: Some(laravel::str::ulid().to_string()),
            target_ticket_reference: None,
        })
    }
}
