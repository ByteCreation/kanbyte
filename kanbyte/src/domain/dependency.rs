//! First-class dependency edges: todo→todo within a ticket and todo/test→ticket
//! (artifacts-and-todos R5). Dependencies gate execution order.

use std::collections::HashMap;

use super::ticket::TicketStatus;
use super::todo::{TodoId, TodoStatus};

/// What a todo waits on: another todo, or a ticket by reference.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DependencyTarget {
    Todo(TodoId),
    Ticket(String),
}

/// Snapshot of prerequisite statuses for gating resolution. Pure input: the
/// dependency graph never reads persistence itself, so services hand it the
/// current statuses (phase D, task 4.4).
#[derive(Clone, Debug, Default)]
pub struct DependencyStatuses {
    pub todos: HashMap<TodoId, TodoStatus>,
    pub tickets: HashMap<String, TicketStatus>,
}

pub trait Dependency {
    /// `blocked` may not execute until `prerequisite` is satisfied.
    fn link(&mut self, blocked: TodoId, prerequisite: DependencyTarget);

    /// Direct prerequisites of `todo`.
    fn prerequisites(&self, todo: &TodoId) -> Vec<DependencyTarget>;

    /// Direct dependents of `todo`: todos gated on it.
    fn dependents(&self, todo: &TodoId) -> Vec<TodoId>;

    /// True when any prerequisite of `todo` is unsatisfied (artifacts-and-todos
    /// R5). Fail-closed: a prerequisite whose status is unknown counts as
    /// unsatisfied, so a todo is never released on missing information.
    fn is_blocked(&self, todo: &TodoId, statuses: &DependencyStatuses) -> bool {
        self.prerequisites(todo)
            .iter()
            .any(|prerequisite| !prerequisite.satisfied_by(statuses))
    }
}

impl DependencyTarget {
    /// A todo prerequisite is satisfied when the todo is `Complete`; a ticket
    /// prerequisite is satisfied when the ticket is `Done` — the single-ticket
    /// lifecycle's only terminal status (there is no `Closed`: a ticket is
    /// never closed by a successor, it advances stage in place). Any other
    /// status (or an unknown one) is not satisfied.
    pub fn satisfied_by(&self, statuses: &DependencyStatuses) -> bool {
        match self {
            DependencyTarget::Todo(id) => statuses.todos.get(id) == Some(&TodoStatus::Complete),
            DependencyTarget::Ticket(reference) => statuses.tickets.get(reference) == Some(&TicketStatus::Done),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct InMemoryDependency {
        links: Vec<(TodoId, DependencyTarget)>,
    }

    impl InMemoryDependency {
        fn new() -> Self {
            Self { links: Vec::new() }
        }
    }

    impl Dependency for InMemoryDependency {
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

    fn todo(id: &str) -> TodoId {
        TodoId::new(id)
    }

    fn statuses_with_todo(id: &str, status: TodoStatus) -> DependencyStatuses {
        let mut statuses = DependencyStatuses::default();
        statuses.todos.insert(todo(id), status);
        statuses
    }

    #[test]
    fn todo_to_todo_dependencies_gate_on_completion() {
        let mut graph = InMemoryDependency::new();
        graph.link(todo("todo-2"), DependencyTarget::Todo(todo("todo-1")));

        let blocked = statuses_with_todo("todo-1", TodoStatus::Future);
        assert!(graph.is_blocked(&todo("todo-2"), &blocked));

        let in_progress = statuses_with_todo("todo-1", TodoStatus::InProgress);
        assert!(graph.is_blocked(&todo("todo-2"), &in_progress));

        let complete = statuses_with_todo("todo-1", TodoStatus::Complete);
        assert!(!graph.is_blocked(&todo("todo-2"), &complete));
    }

    #[test]
    fn todo_to_ticket_dependencies_gate_on_ticket_completion() {
        let mut graph = InMemoryDependency::new();
        graph.link(todo("todo-1"), DependencyTarget::Ticket("KB-1".to_string()));

        let pending = DependencyStatuses {
            tickets: HashMap::from([("KB-1".to_string(), TicketStatus::Pending)]),
            ..Default::default()
        };
        assert!(graph.is_blocked(&todo("todo-1"), &pending));

        let in_progress = DependencyStatuses {
            tickets: HashMap::from([("KB-1".to_string(), TicketStatus::InProgress)]),
            ..Default::default()
        };
        assert!(graph.is_blocked(&todo("todo-1"), &in_progress));

        let done = DependencyStatuses {
            tickets: HashMap::from([("KB-1".to_string(), TicketStatus::Done)]),
            ..Default::default()
        };
        assert!(!graph.is_blocked(&todo("todo-1"), &done));
    }

    #[test]
    fn gating_is_fail_closed_on_unknown_statuses() {
        let mut graph = InMemoryDependency::new();
        graph.link(todo("todo-2"), DependencyTarget::Todo(todo("todo-1")));
        graph.link(todo("todo-3"), DependencyTarget::Ticket("KB-9".to_string()));

        let empty = DependencyStatuses::default();
        assert!(graph.is_blocked(&todo("todo-2"), &empty));
        assert!(graph.is_blocked(&todo("todo-3"), &empty));
    }

    #[test]
    fn all_prerequisites_must_be_satisfied() {
        let mut graph = InMemoryDependency::new();
        graph.link(todo("todo-3"), DependencyTarget::Todo(todo("todo-1")));
        graph.link(todo("todo-3"), DependencyTarget::Todo(todo("todo-2")));

        let mut statuses = statuses_with_todo("todo-1", TodoStatus::Complete);
        statuses.todos.insert(todo("todo-2"), TodoStatus::Paused);
        assert!(graph.is_blocked(&todo("todo-3"), &statuses));

        statuses.todos.insert(todo("todo-2"), TodoStatus::Complete);
        assert!(!graph.is_blocked(&todo("todo-3"), &statuses));
    }

    #[test]
    fn todos_without_prerequisites_are_never_blocked() {
        let graph = InMemoryDependency::new();

        assert!(!graph.is_blocked(&todo("todo-1"), &DependencyStatuses::default()));
        assert!(graph.prerequisites(&todo("todo-1")).is_empty());
    }

    #[test]
    fn dependents_are_the_inverse_of_prerequisites() {
        let mut graph = InMemoryDependency::new();
        graph.link(todo("todo-2"), DependencyTarget::Todo(todo("todo-1")));
        graph.link(todo("todo-3"), DependencyTarget::Todo(todo("todo-1")));
        graph.link(todo("todo-4"), DependencyTarget::Ticket("KB-1".to_string()));

        assert_eq!(graph.dependents(&todo("todo-1")), [todo("todo-2"), todo("todo-3")]);
        assert!(graph.dependents(&todo("todo-4")).is_empty());
        assert_eq!(
            graph.prerequisites(&todo("todo-4")),
            [DependencyTarget::Ticket("KB-1".to_string())]
        );
    }
}
