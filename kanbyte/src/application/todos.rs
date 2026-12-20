//! Todo service (Phase E-1a): the application glue the todo endpoints need —
//! list with ticket context, status update, pause/resume, and the
//! send-message channel (artifacts-and-todos R2/R3; board-ui R6).
//!
//! FLAG E1a: additive application module — no Phase D service covered
//! todo-level transitions (the todos repository's `set_status` docs name the
//! event a service concern, and Phase D left it unwired), and the HTTP
//! handlers must not reach repositories directly (decision 13).
//!
//! Guard rules:
//!
//! - **Record-only todos are display-only** (artifacts-and-todos R3: review
//!   findings, greyed out) — every action on one is refused (422).
//! - **Actions on Done tickets are refused** (409 — Done is terminal,
//!   ticket-lifecycle R5); inactive tickets refuse too (422 — restore
//!   first), mirroring the pipeline engine's actionable rule.
//! - **Pause applies to in-progress todos only** (board-ui R6: the popup
//!   exists on in-progress rows); resume applies to paused todos only and
//!   returns them to `in-progress` (the status they were paused from — the
//!   schema keeps no pre-pause status, and a paused todo's work resumes as
//!   in-progress).
//! - **Dependency gating** (artifacts-and-todos R5; FLAG E-1b): every status
//!   transition through [`TodoService::update_status`] and every
//!   [`TodoService::resume`] checks the [`DependencyResolver`] BEFORE the
//!   transition — a BLOCKED todo (a prerequisite unsatisfied in the live
//!   snapshot) refuses with 422 carrying the blocking dependency detail.
//!   [`TodoService::pause`] is EXEMPT: halting work is never execution-
//!   relevant (a todo that became blocked mid-flight may still be paused;
//!   resuming it then refuses until the prerequisite completes).

use crate::application::dependencies::DependencyResolver;
use crate::application::event_log::EventLogService;
use crate::domain::{
    Actor, DependencyStatuses, DependencyTarget, EventKind, Ticket as TicketTrait, TicketStatus, TodoId, TodoStatus,
};
use crate::infra::sqlite::artifacts::ArtifactRepository;
use crate::infra::sqlite::tickets::TicketRepository;
use crate::infra::sqlite::todos::{TodoRepository, TodoView};

/// One todo with its owning ticket reference (the list payload): todos hang
/// off artifacts, artifacts off tickets — the board's card rows need the
/// ticket context.
#[derive(Clone, Debug)]
pub struct TodoListItem {
    pub todo: TodoView,
    /// `None` only if the todo's artifact row is missing (should not happen:
    /// todos are only ever created on artifacts).
    pub ticket_reference: Option<String>,
}

/// Parses a todo status from its API string form (the model's kebab-case
/// names). `None` for unknown values — the handler turns that into a 422.
pub fn parse_todo_status(value: &str) -> Option<TodoStatus> {
    match value {
        "future" => Some(TodoStatus::Future),
        "in-progress" => Some(TodoStatus::InProgress),
        "complete" => Some(TodoStatus::Complete),
        "paused" => Some(TodoStatus::Paused),
        "record-only" => Some(TodoStatus::RecordOnly),
        _ => None,
    }
}

fn status_word(status: TodoStatus) -> &'static str {
    match status {
        TodoStatus::Future => "future",
        TodoStatus::InProgress => "in-progress",
        TodoStatus::Complete => "complete",
        TodoStatus::Paused => "paused",
        TodoStatus::RecordOnly => "record-only",
    }
}

fn ticket_status_word(status: TicketStatus) -> &'static str {
    match status {
        TicketStatus::Pending => "pending",
        TicketStatus::GreenLit => "green-lit",
        TicketStatus::InProgress => "in-progress",
        TicketStatus::Closed => "closed",
        TicketStatus::Done => "done",
        TicketStatus::Inactive => "inactive",
    }
}

/// The todo service: list, status transitions, pause/resume, and the
/// send-message channel — every state change logged through the event hub.
#[derive(Clone, Copy, Debug, Default)]
pub struct TodoService {
    todos: TodoRepository,
    artifacts: ArtifactRepository,
    tickets: TicketRepository,
    events: EventLogService,
    dependencies: DependencyResolver,
}

impl TodoService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every todo, oldest first, with its owning ticket reference.
    pub async fn list(&self) -> laravel::Result<Vec<TodoListItem>> {
        let mut items = Vec::new();
        for todo in self.todos.all().await? {
            let ticket_reference = self
                .artifacts
                .find(todo.artifact_id)
                .await?
                .map(|artifact| artifact.ticket_reference);
            items.push(TodoListItem { todo, ticket_reference });
        }
        Ok(items)
    }

    /// Sets a todo's status, logged as `TodoStatusChanged` (artifacts-and-
    /// todos R3). Record-only todos refuse every action (422); the ticket's
    /// Done/inactive state guards apply (409/422); dependency gating applies
    /// (422 while a prerequisite is unsatisfied — see [`ensure_unblocked`]).
    pub async fn update_status(&self, todo_id: &str, status: TodoStatus, actor: Actor) -> laravel::Result<TodoView> {
        let (_, ticket_reference) = self.require_actionable(todo_id).await?;
        self.ensure_unblocked(todo_id).await?;
        let todo = self.todos.set_status(todo_id, status).await?;
        self.events
            .record(
                &ticket_reference,
                EventKind::TodoStatusChanged,
                actor,
                format!("todo {todo_id} status changed to {}", status_word(status)),
            )
            .await?;
        Ok(todo)
    }

    /// Pauses an in-progress todo (board-ui R6): status `paused`, logged as
    /// `Paused`. Only an in-progress todo pauses (422 otherwise). Dependency
    /// gating does NOT apply here (module docs: halting work is never
    /// execution-relevant) — a todo that became blocked mid-flight can still
    /// pause; resuming it then refuses until the prerequisite completes.
    pub async fn pause(&self, todo_id: &str, actor: Actor) -> laravel::Result<TodoView> {
        let (todo, ticket_reference) = self.require_actionable(todo_id).await?;
        if todo.status != TodoStatus::InProgress {
            return Err(laravel::abort_with(
                422,
                format!(
                    "todo {todo_id} is {} — only an in-progress todo pauses",
                    status_word(todo.status)
                ),
            ));
        }
        let todo = self.todos.set_status(todo_id, TodoStatus::Paused).await?;
        self.events
            .record(
                &ticket_reference,
                EventKind::Paused,
                actor,
                format!("todo {todo_id} paused"),
            )
            .await?;
        Ok(todo)
    }

    /// Resumes a paused todo (board-ui R6): back to `in-progress`, logged as
    /// `Resumed`. Only a paused todo resumes (422 otherwise); dependency
    /// gating applies — resuming a blocked todo refuses (422) until its
    /// prerequisite completes.
    pub async fn resume(&self, todo_id: &str, actor: Actor) -> laravel::Result<TodoView> {
        let (todo, ticket_reference) = self.require_actionable(todo_id).await?;
        if todo.status != TodoStatus::Paused {
            return Err(laravel::abort_with(
                422,
                format!(
                    "todo {todo_id} is {} — only a paused todo resumes",
                    status_word(todo.status)
                ),
            ));
        }
        self.ensure_unblocked(todo_id).await?;
        let todo = self.todos.set_status(todo_id, TodoStatus::InProgress).await?;
        self.events
            .record(
                &ticket_reference,
                EventKind::Resumed,
                actor,
                format!("todo {todo_id} resumed"),
            )
            .await?;
        Ok(todo)
    }

    /// The send-message channel (board-ui R6): a typed prompt for the agent
    /// executing the todo's ticket, logged as `MessageInjected` on the
    /// ticket. Record-only todos refuse (422 — display-only); the ticket's
    /// Done/inactive state guards apply (409/422).
    ///
    /// FLAG E1a → E-1b (documented decisions): this service layer records the
    /// event ONLY; Phase E-1b adds best-effort live delivery ABOVE this layer
    /// — the handler calls
    /// [`deliver_to_todo_owner`](crate::application::delivery::deliver_to_todo_owner)
    /// after the event is recorded (fail-soft — the event log remains the
    /// record; the run-level path
    /// ([`AgentSupervisorService::inject_message`](crate::application::agent_supervisor::AgentSupervisorService::inject_message))
    /// remains the service-level capability).
    pub async fn send_message(&self, todo_id: &str, message: &str, actor: Actor) -> laravel::Result<TodoView> {
        let (todo, ticket_reference) = self.require_actionable(todo_id).await?;
        self.events
            .record(
                &ticket_reference,
                EventKind::MessageInjected,
                actor,
                format!("message for the executing agent of todo {todo_id}: {message}"),
            )
            .await?;
        Ok(todo)
    }

    /// The dependency-gating enforcement point (artifacts-and-todos R5;
    /// FLAG E-1b): refuses a status transition while ANY prerequisite of
    /// `todo_id` is unsatisfied in the live status snapshot (the resolver's
    /// fail-closed rule), with 422 carrying the blocking dependency detail.
    /// No dependency edges ⇒ never blocked (the pre-E-1b behavior).
    async fn ensure_unblocked(&self, todo_id: &str) -> laravel::Result<()> {
        let id = TodoId::new(todo_id);
        if !self.dependencies.is_blocked(&id).await? {
            return Ok(());
        }
        let statuses = self.dependencies.statuses().await?;
        let mut blockers = Vec::new();
        for prerequisite in self.dependencies.prerequisites(&id).await? {
            if !prerequisite.satisfied_by(&statuses) {
                blockers.push(describe_prerequisite(&prerequisite, &statuses));
            }
        }
        Err(laravel::abort_with(
            422,
            format!(
                "todo {todo_id} is blocked — prerequisite(s) not satisfied: {}",
                blockers.join("; ")
            ),
        ))
    }

    /// Loads a todo and the actionable guard chain: todo exists (404), is
    /// not record-only (422), and its ticket is neither Done (409 —
    /// terminal) nor inactive (422 — restore first). Returns the todo and
    /// its ticket reference (the event target).
    async fn require_actionable(&self, todo_id: &str) -> laravel::Result<(TodoView, String)> {
        let todo = self
            .todos
            .find_by_todo_id(todo_id)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("todo {todo_id} does not exist")))?;
        if todo.status == TodoStatus::RecordOnly {
            return Err(laravel::abort_with(
                422,
                format!("todo {todo_id} is record-only — review findings are display-only and cannot be actioned"),
            ));
        }
        let ticket_reference = self
            .artifacts
            .find(todo.artifact_id)
            .await?
            .map(|artifact| artifact.ticket_reference)
            .ok_or_else(|| laravel::abort_with(404, format!("todo {todo_id}'s artifact does not exist")))?;
        let ticket = self
            .tickets
            .find_by_reference(&ticket_reference)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {ticket_reference} does not exist")))?;
        if ticket.is_terminal() {
            return Err(laravel::abort_with(
                409,
                format!("ticket {ticket_reference} is Done — Done is terminal, no further action is accepted"),
            ));
        }
        if ticket.is_inactive() {
            return Err(laravel::abort_with(
                422,
                format!("ticket {ticket_reference} is inactive (soft-deleted); restore it before acting on its todos"),
            ));
        }
        Ok((todo, ticket_reference))
    }
}

/// One blocking prerequisite in the 422 detail: what it is and the live status
/// that fails the satisfaction rule (a todo prerequisite needs `Complete`; a
/// ticket prerequisite needs `Closed` or `Done`). Unknown statuses describe
/// themselves as unknown — the resolver's fail-closed rule treats them as
/// unsatisfied, and the detail says why.
fn describe_prerequisite(target: &DependencyTarget, statuses: &DependencyStatuses) -> String {
    match target {
        DependencyTarget::Todo(prerequisite) => {
            let status = statuses
                .todos
                .get(prerequisite)
                .map_or("unknown", |status| status_word(*status));
            format!("todo {prerequisite} is {status} (needs complete)")
        }
        DependencyTarget::Ticket(reference) => {
            let status = statuses
                .tickets
                .get(reference)
                .map_or("unknown", |status| ticket_status_word(*status));
            format!("ticket {reference} is {status} (needs closed or done)")
        }
    }
}
