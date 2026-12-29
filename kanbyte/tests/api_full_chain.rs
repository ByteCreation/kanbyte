//! Phase G-2 gate — the full-lifecycle happy path (task 7.2; done-checklist
//! item 1): one ticket walks Brief → Spec → Tasks → execute → Review → Test →
//! Done end-to-end through the API, and the dual-path parity of the WHOLE
//! lifecycle.
//!
//! The transition-level suites each cover one hop (tests/pipeline_engine.rs)
//! or one endpoint family (tests/api_pipeline*.rs), and the contract pilots
//! compare PARTIAL paths across the two channels — what was missing is the
//! single integration test that walks the entire lifecycle and proves the
//! done-checklist end state: ONE ticket reaching the born-terminal Done
//! stage with its database id surfaced, the complete event log on its own
//! history, and no successor ever minted. The second test drives an
//! equivalent lifecycle through the agent API path and proves the full-path
//! event parity (api-parity R2): identical event-log shape, only the
//! recorded actor differing.
//!
//! Pre-state fixtures: todos hang off artifacts, and artifacts are written by
//! the stage execution side (there is no API endpoint that creates todos), so
//! the artifact+todo rows are seeded repository-level (the established test
//! pattern — see tests/api_pipeline_outcomes.rs). Every ACTION under test
//! goes through the API.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

// The dual-path harness lives in `tests/contract/parity.rs`; this file is a
// crate root, so the module needs an explicit path (same pattern as
// tests/contract.rs — a plain `mod parity;` would resolve to tests/parity.rs).
// The harness serves several test binaries; this one uses a subset (its
// full-lifecycle comparison checks actor attribution per side instead of the
// uniform-actor assertion, because the auto-advance transition records
// `auto` on both sides), hence the scoped dead-code allow.
#[path = "contract/parity.rs"]
#[allow(dead_code)]
mod parity;

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketStatus};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::TicketRepository;
use app::infra::sqlite::todos::TodoRepository;

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — the lifecycle driver creates tickets.
#[path = "essential_config/support.rs"]
mod essential_config;

/// Fake, non-secret placeholder token value (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-full-chain-agent-000000000000";

/// Attaches the scoped token when present — the same request builder for
/// both channels (UI path = no token ⇒ HumanUi; agent path = token ⇒ its
/// channel). The macro's two arms build the same builder type, so the call
/// site chains `.json()`/`.await` identically either way.
macro_rules! api {
    ($app:expr, $method:ident, $path:expr, $token:expr) => {
        match $token {
            Some(token) => $app.$method($path).token(token),
            None => $app.$method($path),
        }
    };
}

/// Drives one full lifecycle Brief → Spec → Tasks → execute → Review → Test →
/// Done through the API and returns the ticket's reference. The reference is
/// deterministic (a global sequence), so `base` is the ticket's ordinal: the
/// first lifecycle is KB-1, a second one KB-2. Every stage trigger moves the
/// SAME ticket in place — no successor is ever minted.
async fn drive_full_lifecycle(app: &Application, token: Option<&str>, base: u32) -> String {
    essential_config::seed().await;
    let reference = format!("KB-{base}");

    // 1. The opening Brief (ticket-lifecycle) + 2. the human gate
    // (pipeline-orchestration R2 — the only human gate before work begins).
    api!(app, post, "/api/tickets", token)
        .json(json!({
            "title": "full lifecycle work",
            "description": "the end-to-end happy path",
            "tags": ["lifecycle"],
        }))
        .await
        .assert_created();
    api!(app, post, format!("/api/tickets/{reference}/green-light"), token)
        .await
        .assert_ok();

    // 3./4. The stage triggers advance the SAME ticket in place
    // (pipeline-orchestration: stage advancement is in place).
    api!(app, post, format!("/api/tickets/{reference}/create-spec"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": reference, "stage": "spec", "status": "pending" } }));
    api!(app, post, format!("/api/tickets/{reference}/create-tasks"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": reference, "stage": "tasks", "status": "pending" } }));

    // 5. Execute the Tasks stage: `go` marks it in-progress; the executing
    // agents drive their todo list to complete through the API.
    api!(app, post, format!("/api/tickets/{reference}/go"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));
    let artifact = ArtifactRepository.create(&reference, Stage::Tasks).await.unwrap();
    let mut todo_ids = Vec::new();
    for _ in 0..2 {
        let todo = TodoRepository.create(artifact.db_id).await.unwrap();
        todo_ids.push(todo.id.as_str().to_string());
    }
    for todo_id in &todo_ids {
        api!(app, patch, format!("/api/todos/{todo_id}/status"), token)
            .json(json!({ "status": "in-progress" }))
            .await
            .assert_ok();
        api!(app, patch, format!("/api/todos/{todo_id}/status"), token)
            .json(json!({ "status": "complete" }))
            .await
            .assert_ok();
    }

    // 6. Execution complete ⇒ the Review stage triggers IN PLACE with actor
    // `auto` (pipeline-orchestration R4).
    api!(app, post, format!("/api/tickets/{reference}/execution-complete"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": reference, "stage": "review", "status": "pending" } }));

    // 7. Review stage: `go` starts its execution; the advance outcome moves
    // the SAME ticket to Test (pipeline-orchestration R3/R6 — the deciding
    // channel is recorded on every event).
    api!(app, post, format!("/api/tickets/{reference}/go"), token)
        .await
        .assert_ok();
    api!(app, post, format!("/api/tickets/{reference}/review-outcome"), token)
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": reference, "stage": "test", "status": "pending" } }));

    // 8. Test stage: `go` starts execution (the SAME ticket is marked
    // in-progress — design.md known deviation); all tests pass ⇒ the ticket
    // lands the terminal Done stage (ticket-lifecycle), in place.
    api!(app, post, format!("/api/tickets/{reference}/go"), token)
        .await
        .assert_ok();
    api!(app, post, format!("/api/tickets/{reference}/test-outcome"), token)
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": reference, "stage": "done", "status": "done" } }));

    reference
}

/// Done-checklist item 1 — the full lifecycle runs end-to-end: ONE ticket
/// reaches the Done stage, born terminal with its database id surfaced
/// (ticket-lifecycle), and no successor was ever minted.
#[laravel::test]
async fn the_full_lifecycle_runs_end_to_end_from_brief_to_done(app: Application) {
    let reference = drive_full_lifecycle(&app, None, 1).await;

    // ONE ticket for the whole lifecycle — nothing was closed, nothing minted.
    let tickets = TicketRepository.all().await.unwrap();
    assert_eq!(tickets.len(), 1, "the lifecycle walks ONE ticket in place");
    let ticket = TicketRepository.find_by_reference(&reference).await.unwrap().unwrap();
    assert_eq!(ticket.stage, Stage::Done);
    assert_eq!(ticket.status, TicketStatus::Done);
    assert!(ticket.is_terminal(), "Done is terminal on arrival");

    // The Done ticket's database reference (ticket-lifecycle;
    // history-and-event-log R2): surfaced by the ticket read AND at the
    // bottom of the History timeline.
    app.get(format!("/api/tickets/{reference}"))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": reference, "db_id": ticket.db_id } }));
    app.get(format!("/api/tickets/{reference}/history"))
        .await
        .assert_ok()
        .assert_json(json!({ "history": { "database_id": ticket.db_id } }));

    // Event log — all on the ticket's own history: the human gate; every
    // stage trigger logged with its stage (history-and-event-log R1); the
    // auto-advance transition rides the `auto` channel
    // (pipeline-orchestration R4); NOTHING was ever closed, and exactly one
    // creation event exists (the ticket's own).
    let events = EventLogService::new().events_for(&reference).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "human_green_light" && event.actor == "human-UI"),
        "the human green-light gate event is logged"
    );
    for stage in ["spec", "tasks", "review", "test", "done"] {
        assert!(
            events
                .iter()
                .any(|event| event.kind == "stage_triggered" && event.stage.as_deref() == Some(stage)),
            "the {stage} stage trigger is logged on the ticket's history"
        );
    }
    assert!(
        events.iter().any(|event| event.kind == "stage_triggered"
            && event.stage.as_deref() == Some("review")
            && event.actor == "auto"),
        "the auto-advanced Review trigger carries the auto channel"
    );
    let all = EventLogService::new().all_events().await.unwrap();
    assert_eq!(
        all.iter().filter(|event| event.kind == "ticket_closed").count(),
        0,
        "no ticket is ever closed — stages advance in place"
    );
    assert_eq!(
        all.iter().filter(|event| event.kind == "ticket_created").count(),
        1,
        "exactly one creation — the one ticket"
    );
}

/// Done-checklist item 1 (the dual-path half) — the full lifecycle also runs
/// via the agent API path: an equivalent second ticket driven with a scoped
/// token produces an identical event-log shape, ONLY the recorded actor
/// differing (api-parity R2). The auto-advance transition records `auto` on
/// BOTH sides — it is not the request channel — so the actor attribution is
/// checked per side rather than with the uniform-actor harness assertion.
#[laravel::test]
async fn the_full_lifecycle_via_the_agent_path_produces_identical_events(app: Application) {
    parity::scoped_token(
        "full-chain-agent",
        AGENT_TOKEN,
        &[
            "tickets:write",
            "todos:write",
            "pipeline:trigger",
            "actor:kanbyte-agent",
        ],
    )
    .await;

    // Lifecycle A — the UI path (no token ⇒ HumanUi): KB-1.
    let side_a = drive_full_lifecycle(&app, None, 1).await;
    // Lifecycle B — the agent API path (scoped token ⇒ Kanbyte agent): KB-2.
    let side_b = drive_full_lifecycle(&app, Some(AGENT_TOKEN), 2).await;

    let all = EventLogService::new().all_events().await.unwrap();
    let events_a = parity::chain_events(&all, std::slice::from_ref(&side_a));
    let events_b = parity::chain_events(&all, std::slice::from_ref(&side_b));
    assert!(!events_a.is_empty());
    assert_eq!(
        events_a.len(),
        events_b.len(),
        "both lifecycles log the same event count"
    );

    // Identical event-log SHAPE (kind + stage + normalized detail)...
    assert_eq!(parity::frames(&events_a), parity::frames(&events_b));

    // ...and ONLY the request channel differing.
    assert!(
        events_a
            .iter()
            .all(|event| event.actor == "human-UI" || event.actor == "auto")
    );
    assert!(
        events_b
            .iter()
            .all(|event| event.actor == "KanByte agent" || event.actor == "auto")
    );
    assert!(events_a.iter().any(|event| event.actor == "human-UI"));
    assert!(events_b.iter().any(|event| event.actor == "KanByte agent"));
    assert!(events_a.iter().any(|event| event.actor == "auto"));
    assert!(events_b.iter().any(|event| event.actor == "auto"));

    // Identical resulting state (modulo the minted references).
    let snapshots_a = parity::ticket_snapshots(&[side_a]).await;
    let snapshots_b = parity::ticket_snapshots(&[side_b]).await;
    assert_eq!(snapshots_a, snapshots_b);
}
