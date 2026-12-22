//! Dual-path contract harness (Phase E-2; task 5.4; api-parity R2).
//!
//! The scaffolding shared by the API-path contract tests: state snapshots +
//! event-sequence normalization + the identical-shape assertion with ONLY the
//! actor field differing. The pilots in `tests/contract.rs` are the two
//! scenarios api-parity R2 mandates — the stage trigger and the todo pause —
//! each driven via BOTH channels (no-token HumanUi vs scoped-token agent).
//!
//! # The normalization rules (the CONTRACT)
//!
//! - **References**: every `KB-{n}` in a detail/title/description becomes
//!   `<REF>`; every `todo-{n}` becomes `<TODO>`. Replacement runs DESCENDING
//!   (`KB-20` before `KB-2`) so no stray digit survives. Two equivalent
//!   chains mint different references, so state and events are compared with
//!   them normalized (the rule the ad-hoc parity tests in the api_* suites
//!   each carried — now owned by ONE module).
//! - **Run ids**: two equivalent chains also mint different `run_id`s (the
//!   DB sequence) — the `run_id` field of a JSON event detail normalizes to
//!   `<RUN>` (the same per-chain-ordinal reason as references; JSON-key
//!   scoped — bare numbers elsewhere are untouched, non-JSON details pass
//!   through reference-normalized).
//! - **Event frames**: the parity projection of an event row is
//!   `(kind, stage, normalized detail)` — the actor is EXCLUDED from the
//!   frame and checked separately: [`assert_dual_path_parity`] proves the two
//!   sequences are identical in shape AND that side A recorded exactly
//!   `actor_a` on every event while side B recorded exactly `actor_b`.
//! - **State snapshots**: ticket snapshots (stage, status, normalized
//!   title/description, tags) and todo snapshots (status, assigned agent,
//!   lineage) compared in chain order.
//!
//! # Where it lives, and how G4 reuses it
//!
//! The harness lives under `tests/` (test scaffolding — the library boundary
//! and `src/testing.rs` stay untouched, per the E-2 file boundary). G4's
//! Playwright leg cannot import this Rust module, so the CONTRACT is the rule
//! set above: it is pinned in `docs/parity-matrix.md` ("Contract harness")
//! and reimplemented in the e2e suite against the SAME parity endpoints (the
//! UI path drives the browser; the API path drives the endpoints with a
//! token). This module is the reference implementation the e2e suite mirrors.

use app::http::handlers::serializers::{stage_str, ticket_status_str, todo_status_str};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::events::StoredEvent;
use app::infra::sqlite::tickets::TicketRepository;
use app::infra::sqlite::todos::TodoRepository;

/// Highest ticket/todo ordinal normalized. Chains in tests stay far below
/// this; the bound only guards the replacement loop.
const MAX_ORDINAL: u32 = 40;

/// Issues a scoped token row (the auth middleware reads it). Callers pass
/// FAKE placeholder values in tests — never real credentials (reviewer N2).
pub async fn scoped_token(name: &str, token: &str, scopes: &[&str]) {
    AgentTokenRepository
        .create(name, token, scopes.iter().map(|scope| (*scope).to_string()).collect())
        .await
        .expect("the token row is created");
}

/// Replaces every `KB-{n}` reference with `<REF>` and every `todo-{n}` id
/// with `<TODO>` — the normalization both parity sides share (two equivalent
/// chains mint different references and todo ids, so only the SHAPE is
/// compared).
pub fn normalize_refs(text: &str) -> String {
    let mut normalized = text.to_string();
    // Descending so KB-20/KB-40 are replaced before KB-2/KB-4 (ascending
    // would leave a stray digit behind: "KB-20" → "<REF>0").
    for ordinal in (1..=MAX_ORDINAL).rev() {
        normalized = normalized.replace(&format!("KB-{ordinal}"), "<REF>");
        normalized = normalized.replace(&format!("todo-{ordinal}"), "<TODO>");
    }
    normalized
}

/// One event frame — the parity projection of an event row: kind + stage +
/// normalized detail. The actor is deliberately NOT part of the frame; it is
/// the one field allowed to differ between the two paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventFrame {
    pub kind: String,
    pub stage: Option<String>,
    pub detail: String,
}

impl EventFrame {
    fn from_event(event: &StoredEvent) -> Self {
        EventFrame {
            kind: event.kind.clone(),
            stage: event.stage.clone(),
            detail: normalize_detail(&event.detail),
        }
    }
}

/// The normalized event detail: references/todo ids ( [`normalize_refs`] )
/// PLUS the per-chain run ordinal — two equivalent chains mint different
/// `run_id`s exactly like different references, so a JSON detail's `run_id`
/// field normalizes to `<RUN>`. JSON-key scoped: a bare number anywhere else
/// in the detail is untouched; a non-JSON detail passes through
/// reference-normalized.
fn normalize_detail(detail: &str) -> String {
    let normalized = normalize_refs(detail);
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&normalized) else {
        return normalized;
    };
    if let Some(object) = value.as_object_mut()
        && object.get("run_id").and_then(serde_json::Value::as_i64).is_some()
    {
        object.insert("run_id".to_string(), serde_json::json!("<RUN>"));
    }
    value.to_string()
}

/// The frames of an event list, in the list's order (the projection compared
/// across the two paths).
pub fn frames(events: &[StoredEvent]) -> Vec<EventFrame> {
    events.iter().map(EventFrame::from_event).collect()
}

/// The chain's events: every event belonging to one of the chain's ticket
/// references, in the input order. Pass the `all_events()` output (seq order)
/// so the filtered subsequence keeps the global append order.
pub fn chain_events(events: &[StoredEvent], references: &[String]) -> Vec<StoredEvent> {
    events
        .iter()
        .filter(|event| references.contains(&event.ticket_reference))
        .cloned()
        .collect()
}

/// The dual-path assertion (api-parity R2): the two event sequences are
/// identical in shape — kind, stage, normalized detail — AND differ ONLY in
/// the recorded actor: every event on side A records `actor_a`, every event
/// on side B records `actor_b`.
pub fn assert_dual_path_parity(side_a: &[StoredEvent], actor_a: &str, side_b: &[StoredEvent], actor_b: &str) {
    assert_eq!(
        frames(side_a),
        frames(side_b),
        "dual-path contract violated: the event-log shapes differ"
    );
    assert!(
        side_a.iter().all(|event| event.actor == actor_a),
        "dual-path contract violated: side A events do not all record {actor_a}"
    );
    assert!(
        side_b.iter().all(|event| event.actor == actor_b),
        "dual-path contract violated: side B events do not all record {actor_b}"
    );
}

/// One ticket's normalized state snapshot — what "identical resulting state"
/// means across the two paths (references normalized; tags are agent-generated
/// words, compared as-is; `assigned_agent` is the registry name add-agent-
/// registry put on the ticket resource — compared as-is, null when unassigned).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketSnapshot {
    pub stage: String,
    pub status: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub assigned_agent: Option<String>,
}

/// The ticket snapshots of the given references, in the given order (chain
/// order — both sides list their chains the same way). Panics on an unknown
/// reference (a parity test must not silently compare a missing ticket).
pub async fn ticket_snapshots(references: &[String]) -> Vec<TicketSnapshot> {
    let mut snapshots = Vec::new();
    for reference in references {
        let ticket = TicketRepository
            .find_by_reference(reference)
            .await
            .expect("the ticket lookup succeeds")
            .unwrap_or_else(|| panic!("ticket {reference} does not exist"));
        snapshots.push(TicketSnapshot {
            stage: stage_str(ticket.stage).to_string(),
            status: ticket_status_str(ticket.status).to_string(),
            title: normalize_refs(&ticket.title),
            description: normalize_refs(&ticket.description),
            tags: ticket.tags.clone(),
            assigned_agent: ticket.assigned_agent.clone(),
        });
    }
    snapshots
}

/// One todo's normalized state snapshot (the lineage pointer is a todo id —
/// normalized like every other reference).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoSnapshot {
    pub status: String,
    pub assigned_agent: Option<String>,
    pub lineage_todo_id: Option<String>,
}

/// The todo snapshots of the given todo ids, in the given order.
pub async fn todo_snapshots(todo_ids: &[String]) -> Vec<TodoSnapshot> {
    let mut snapshots = Vec::new();
    for todo_id in todo_ids {
        let todo = TodoRepository
            .find_by_todo_id(todo_id)
            .await
            .expect("the todo lookup succeeds")
            .unwrap_or_else(|| panic!("todo {todo_id} does not exist"));
        snapshots.push(TodoSnapshot {
            status: todo_status_str(todo.status).to_string(),
            assigned_agent: todo.assigned_agent.clone(),
            lineage_todo_id: todo.lineage_todo_id.as_deref().map(normalize_refs),
        });
    }
    snapshots
}
