//! JSON shaping shared by the API handlers (Phase E-1a): domain/infra views
//! → response JSON. Serialization is an HTTP concern, so it lives in the
//! handler layer; the strings mirror the models' serde names (the kebab-case
//! status names and lowercase stage names the DB columns use).

use serde_json::{Value, json};

use crate::application::todos::TodoListItem;
use crate::domain::{AgentRegistryEntry, ArtifactVersion, RunStatus, Stage, SubAgentRole, TicketStatus, TodoStatus};
use crate::infra::sqlite::runs::AgentRunView;
use crate::infra::sqlite::stage_prompts::StagePromptView;
use crate::infra::sqlite::tickets::TicketView;

// The event-row wire shape lives with the SSE adapter (its canonical home —
// the stream and the History timeline must never drift apart); the timeline
// handler keeps importing it from here.
pub use crate::infra::sse::event_json;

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

/// The pipeline's board column order (board-ui R1; `overall.drawio`): the
/// single source for the stage columns both the API board handler and the
/// web Board page render — one assembly, no duplicated board logic
/// (design decision 9: the UI is a thin client over the same data).
const BOARD_ORDER: [Stage; 6] = [
    Stage::Brief,
    Stage::Spec,
    Stage::Tasks,
    Stage::Review,
    Stage::Test,
    Stage::Done,
];

/// The stage-grouped board columns (board-ui R1): one `{ stage, tickets }`
/// entry per pipeline stage in board order (empty columns included, so the
/// UI renders stable columns). Shared by `GET /api/board` (which wraps it in
/// its `{ board: … }` response envelope) and the web Board page handler
/// (whose `board` prop IS the column list) — one assembly, the two can never
/// drift apart (design decision 9: the UI is a thin client over the same
/// data).
pub fn board_columns(tickets: &[TicketView]) -> Vec<Value> {
    BOARD_ORDER
        .into_iter()
        .map(|stage| {
            json!({
                "stage": stage_str(stage),
                "tickets": tickets
                    .iter()
                    .filter(|ticket| ticket.stage == stage)
                    .map(ticket_json)
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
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
/// R6; history-and-event-log R2). `assigned_agent` is the registry name the
/// ticket carries (add-agent-registry D3), or null when unassigned.
pub fn ticket_json(ticket: &TicketView) -> Value {
    json!({
        "db_id": ticket.db_id,
        "reference": ticket.reference,
        "title": ticket.title,
        "description": ticket.description,
        "stage": stage_str(ticket.stage),
        "status": ticket_status_str(ticket.status),
        "tags": ticket.tags,
        "assigned_agent": ticket.assigned_agent,
    })
}

/// One agent registry entry (add-agent-registry D2): the name (the unique
/// assignment key), the role label, the optional model pin, the optional icon
/// source, and the pool flag. Shared by the parity endpoints and the board /
/// settings pages' `agents` data (one assembly, the clients can't drift).
pub fn agent_json(entry: &AgentRegistryEntry) -> Value {
    json!({
        "name": entry.name,
        "role": entry.role,
        "model": entry.model,
        "icon": entry.icon,
        "enabled": entry.enabled,
    })
}

pub fn todo_json(item: &TodoListItem) -> Value {
    json!({
        "db_id": item.todo.db_id,
        "id": item.todo.id.as_str(),
        "status": todo_status_str(item.todo.status),
        "description": item.todo.description,
        "assigned_agent": item.todo.assigned_agent,
        "artifact_id": item.todo.artifact_id,
        "ticket_reference": item.ticket_reference,
        "lineage_todo_id": item.todo.lineage_todo_id,
    })
}

pub fn run_status_str(status: RunStatus) -> &'static str {
    match status {
        RunStatus::Active => "active",
        RunStatus::Paused => "paused",
        RunStatus::Stalled => "stalled",
        RunStatus::Completed => "completed",
    }
}

/// One agent run (the heartbeat endpoint's resource): the run's identity,
/// pairing (ticket reference + role), session, liveness counters.
pub fn run_json(run: &AgentRunView) -> Value {
    json!({
        "db_id": run.db_id,
        "ticket_reference": run.ticket_reference,
        "role": run.role.map(SubAgentRole::display_name),
        "session_name": run.session_name,
        "status": run_status_str(run.status),
        "heartbeat_count": run.heartbeat_count,
        "signoff_iterations": run.signoff_iterations,
    })
}

/// One agent run's BOARD summary (add-session-recovery D6): the launch menu's
/// per-run line — id, session name, status, and the herdr tab presence. The
/// board page's per-card run summaries carry this shape (single fetch, no
/// N+1 — the registry-icon-map pattern); session availability is NOT here: it
/// is checked server-side at action time (reconnect 409 → the menu offers
/// restart), so the payload stays a pure DB read.
pub fn run_summary_json(run: &AgentRunView) -> Value {
    json!({
        "db_id": run.db_id,
        "role": run.role.map(SubAgentRole::display_name),
        "session_name": run.session_name,
        "status": run_status_str(run.status),
        "has_tab": run.herdr_tab.is_some(),
        // The reconnect candidate signal the launch menu renders (D6): the
        // run carries an OpenCode session on record. LIVE availability is
        // deliberately NOT here — the reconnect endpoint probes it at action
        // time (409 → the menu offers restart), keeping the payload a pure
        // DB read (no N+1 server-side HTTP).
        "has_session": run.opencode_session_id.is_some(),
        "owning": run.role.is_none(),
    })
}

/// One artifact version (artifacts-and-todos R1: immutable, append-only).
pub fn artifact_version_json(version: &ArtifactVersion) -> Value {
    json!({
        "version": version.version(),
        "content": version.content(),
    })
}

/// One stage-prompt version (agent-integration R5: the current version or an
/// entry of the version log).
pub fn prompt_json(prompt: &StagePromptView) -> Value {
    json!({
        "stage": stage_str(prompt.stage),
        "version": prompt.version,
        "content": prompt.content,
    })
}
