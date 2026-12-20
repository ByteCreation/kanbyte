//! Todo items within artifacts: globally unique never-reused ids, status
//! lifecycle, and assigned agents (artifacts-and-todos R2/R3/R4; design
//! decision 6).

use std::fmt;

/// Globally unique, never-reused todo identifier, preserved across all ticket
/// versions and the full ticket history (design decision 6). Uniqueness and
/// never-reuse are enforced at construction and by DB constraints (phase C);
/// the trait contract is that the id identifies exactly one todo forever.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TodoId(String);

impl TodoId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TodoId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Todo lifecycle (artifacts-and-todos R3; GLOSSARY "Todo statuses").
/// `RecordOnly` todos (review findings) are display-only and never actionable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TodoStatus {
    Future,
    InProgress,
    Complete,
    Paused,
    RecordOnly,
}

pub trait Todo {
    fn id(&self) -> &TodoId;

    fn status(&self) -> TodoStatus;

    fn set_status(&mut self, status: TodoStatus);

    /// Assigned agent identity displayed on the task/review/test row
    /// (artifacts-and-todos R4).
    fn assigned_agent(&self) -> Option<&str>;

    fn assign_agent(&mut self, agent: impl AsRef<str>);

    fn is_record_only(&self) -> bool {
        self.status() == TodoStatus::RecordOnly
    }

    /// Record-only todos cannot be actioned (artifacts-and-todos R3); every
    /// other status is actionable at the todo level (gating is the
    /// `Dependency` trait's concern).
    fn is_actionable(&self) -> bool {
        self.status() != TodoStatus::RecordOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct InMemoryTodo {
        id: TodoId,
        status: TodoStatus,
        assigned_agent: Option<String>,
    }

    impl Todo for InMemoryTodo {
        fn id(&self) -> &TodoId {
            &self.id
        }
        fn status(&self) -> TodoStatus {
            self.status
        }
        fn set_status(&mut self, status: TodoStatus) {
            self.status = status;
        }
        fn assigned_agent(&self) -> Option<&str> {
            self.assigned_agent.as_deref()
        }
        fn assign_agent(&mut self, agent: impl AsRef<str>) {
            self.assigned_agent = Some(agent.as_ref().to_string());
        }
    }

    /// Test double for id minting: demonstrates the never-reuse contract
    /// (DB-enforced in phase C, task 3.2). Retired ids are never re-issued.
    struct TodoIdMinter {
        next: u64,
        retired: HashSet<TodoId>,
    }

    impl TodoIdMinter {
        fn new() -> Self {
            Self {
                next: 1,
                retired: HashSet::new(),
            }
        }

        fn mint(&mut self) -> TodoId {
            let id = TodoId::new(format!("todo-{}", self.next));
            self.next += 1;
            debug_assert!(!self.retired.contains(&id));
            id
        }

        fn retire(&mut self, id: TodoId) {
            self.retired.insert(id);
        }
    }

    #[test]
    fn ids_are_never_reused() {
        let mut minter = TodoIdMinter::new();
        let first = minter.mint();
        minter.retire(first.clone());

        let second = minter.mint();

        assert_ne!(first, second);
        assert_eq!(first.as_str(), "todo-1");
        assert_eq!(second.as_str(), "todo-2");
    }

    #[test]
    fn id_is_stable_across_status_changes() {
        let mut todo = InMemoryTodo {
            id: TodoId::new("todo-1"),
            status: TodoStatus::Future,
            assigned_agent: None,
        };

        todo.set_status(TodoStatus::InProgress);
        todo.set_status(TodoStatus::Complete);

        assert_eq!(todo.id().as_str(), "todo-1");
    }

    #[test]
    fn status_lifecycle_covers_every_state_including_pause_resume() {
        let mut todo = InMemoryTodo {
            id: TodoId::new("todo-2"),
            status: TodoStatus::Future,
            assigned_agent: None,
        };

        todo.set_status(TodoStatus::InProgress);
        assert_eq!(todo.status(), TodoStatus::InProgress);
        todo.set_status(TodoStatus::Paused);
        assert_eq!(todo.status(), TodoStatus::Paused);
        todo.set_status(TodoStatus::InProgress);
        assert_eq!(todo.status(), TodoStatus::InProgress);
        todo.set_status(TodoStatus::Complete);
        assert_eq!(todo.status(), TodoStatus::Complete);
    }

    #[test]
    fn record_only_todos_are_not_actionable() {
        let todo = InMemoryTodo {
            id: TodoId::new("todo-3"),
            status: TodoStatus::RecordOnly,
            assigned_agent: None,
        };

        assert!(todo.is_record_only());
        assert!(!todo.is_actionable());
    }

    #[test]
    fn every_other_status_is_actionable() {
        for status in [
            TodoStatus::Future,
            TodoStatus::InProgress,
            TodoStatus::Complete,
            TodoStatus::Paused,
        ] {
            let todo = InMemoryTodo {
                id: TodoId::new("todo-4"),
                status,
                assigned_agent: None,
            };
            assert!(!todo.is_record_only());
            assert!(todo.is_actionable(), "{status:?} should be actionable");
        }
    }

    #[test]
    fn assigned_agent_is_exposed_once_set() {
        let mut todo = InMemoryTodo {
            id: TodoId::new("todo-5"),
            status: TodoStatus::Future,
            assigned_agent: None,
        };
        assert_eq!(todo.assigned_agent(), None);

        todo.assign_agent("TASK-EXECUTOR ada");

        assert_eq!(todo.assigned_agent(), Some("TASK-EXECUTOR ada"));
    }
}
