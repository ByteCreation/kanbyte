//! JSON shaping shared by the API handlers (Phase E-1a): domain/infra views
//! → response JSON. Serialization is an HTTP concern, so it lives in the
//! handler layer; the strings mirror the models' serde names (the kebab-case
//! status names and lowercase stage names the DB columns use).

use serde_json::{Value, json};

use crate::application::todos::TodoListItem;
use crate::domain::{Stage, TicketStatus, TodoStatus};
use crate::infra::sqlite::events::StoredEvent;
use crate::infra::sqlite::tickets::TicketView;

pub fn stage_str(stage: Stage) -> &'static str {
    match stage {
        Stage::Brief => "brief",
        Stage::Spec => "spec",
        Stage::Tasks => "tasks",
        Stage::Review => "review",
        Stage::Test => "test",
        Stage::Done => "done",
    }
}

pub fn ticket_status_str(status: TicketStatus) -> &'static str {
    match status {
        TicketStatus::Pending => "pending",
        TicketStatus::GreenLit => "green-lit",
        TicketStatus::InProgress => "in-progress",
        TicketStatus::Closed => "closed",
        TicketStatus::Done => "done",
        TicketStatus::Inactive => "inactive",
    }
}

pub fn todo_status_str(status: TodoStatus) -> &'static str {
    match status {
        TodoStatus::Future => "future",
        TodoStatus::InProgress => "in-progress",
        TodoStatus::Complete => "complete",
        TodoStatus::Paused => "paused",
        TodoStatus::RecordOnly => "record-only",
    }
}

/// A ticket's JSON resource. `db_id` is always present — the Done card and
/// the History footer show it for direct database lookup (ticket-lifecycle
/// R6; history-and-event-log R2).
pub fn ticket_json(ticket: &TicketView) -> Value {
    json!({
        "db_id": ticket.db_id,
        "reference": ticket.reference,
        "title": ticket.title,
        "description": ticket.description,
        "stage": stage_str(ticket.stage),
        "status": ticket_status_str(ticket.status),
        "tags": ticket.tags,
    })
}

pub fn todo_json(item: &TodoListItem) -> Value {
    json!({
        "db_id": item.todo.db_id,
        "id": item.todo.id.as_str(),
        "status": todo_status_str(item.todo.status),
        "assigned_agent": item.todo.assigned_agent,
        "artifact_id": item.todo.artifact_id,
        "ticket_reference": item.ticket_reference,
        "lineage_todo_id": item.todo.lineage_todo_id,
    })
}

/// One event-log row (the History timeline). The stored kind/stage strings
/// pass through as-is — they ARE the canonical stored forms
/// (`infra::sqlite::mapping`), so the timeline needs no re-parsing.
pub fn event_json(event: &StoredEvent) -> Value {
    json!({
        "seq": event.seq,
        "kind": event.kind,
        "stage": event.stage,
        "actor": event.actor,
        "detail": event.detail,
        "occurred_at": event.occurred_at.to_string(),
    })
}
