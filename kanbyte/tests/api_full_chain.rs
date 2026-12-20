//! Phase G-2 gate — the full-chain happy path (task 7.2; done-checklist
//! item 1): Brief → Spec → Tasks → execute → Review → Test → Done runs
//! end-to-end through the API, and the dual-path parity of the WHOLE chain.
//!
//! The transition-level suites each cover one hop (tests/pipeline_engine.rs)
//! or one endpoint family (tests/api_pipeline*.rs), and the contract pilots
//! compare PARTIAL chains across the two paths — what was missing is the
//! single integration test that walks the entire chain and proves the
//! done-checklist end state: a six-ticket chain with every predecessor
//! closed, the born-terminal Done ticket with its database id surfaced, the
//! cycle-safe graph, and the complete event log. The second test drives an
//! equivalent chain through the agent API path and proves the full-chain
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
// full-chain comparison checks actor attribution per side instead of the
// uniform-actor assertion, because the auto-advance transition records
// `auto` on both sides), hence the scoped dead-code allow.
#[path = "contract/parity.rs"]
#[allow(dead_code)]
mod parity;

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketChain, TicketStatus};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::chain::ChainRepository;
use app::infra::sqlite::tickets::TicketRepository;
use app::infra::sqlite::todos::TodoRepository;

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

/// Drives one full chain Brief → Spec → Tasks → execute → Review → Test →
/// Done through the API and returns the six minted references in chain
/// order. References are deterministic (a global sequence), so `base` is the
/// Brief's ordinal: the first chain is KB-1..KB-6, a second chain KB-7..KB-12.
async fn drive_full_chain(app: &Application, token: Option<&str>, base: u32) -> Vec<String> {
    let reference = |offset: u32| format!("KB-{}", base + offset);
    let (brief, spec, tasks, review, test, done) = (
        reference(0),
        reference(1),
        reference(2),
        reference(3),
        reference(4),
        reference(5),
    );

    // 1. The opening Brief (ticket-lifecycle R1) + 2. the human gate
    // (pipeline-orchestration R2 — the only human gate before work begins).
    api!(app, post, "/api/tickets", token)
        .json(json!({
            "title": "full chain work",
            "description": "the end-to-end happy path",
            "tags": ["chain"],
        }))
        .await
        .assert_created();
    api!(app, post, format!("/api/tickets/{brief}/green-light"), token)
        .await
        .assert_ok();

    // 3./4. Stage generation closes the predecessor (pipeline-orchestration
    // R1): the Spec closes the Brief, the Tasks ticket closes the Spec.
    api!(app, post, format!("/api/tickets/{brief}/create-spec"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": spec, "stage": "spec", "status": "pending" } }));
    api!(app, post, format!("/api/tickets/{spec}/create-tasks"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": tasks, "stage": "tasks", "status": "pending" } }));

    // 5. Execute the Tasks stage: `go` marks it in-progress until its
    // successor generates (ticket-lifecycle R2); the executing agents drive
    // their todo list to complete through the API.
    api!(app, post, format!("/api/tickets/{tasks}/go"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "stage": "tasks", "status": "in-progress" } }));
    let artifact = ArtifactRepository.create(&tasks, Stage::Tasks).await.unwrap();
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

    // 6. Execution complete ⇒ the Review ticket generates with actor `auto`
    // (pipeline-orchestration R4) and the Tasks ticket closes.
    api!(app, post, format!("/api/tickets/{tasks}/execution-complete"), token)
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": review, "stage": "review", "status": "pending" } }));

    // 7. Review stage: `go` starts its execution; the advance outcome
    // generates the Test ticket and closes Review (pipeline-orchestration
    // R3/R6 — the deciding channel is recorded on every event).
    api!(app, post, format!("/api/tickets/{review}/go"), token)
        .await
        .assert_ok();
    api!(app, post, format!("/api/tickets/{review}/review-outcome"), token)
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": test, "stage": "test", "status": "pending" } }));

    // 8. Test stage: `go` starts execution (the TEST ticket is marked
    // in-progress — the design.md known deviation); all tests pass ⇒ the
    // Done ticket, born terminal (ticket-lifecycle R5), generates and Test
    // closes (pipeline-orchestration R1).
    api!(app, post, format!("/api/tickets/{test}/go"), token)
        .await
        .assert_ok();
    api!(app, post, format!("/api/tickets/{test}/test-outcome"), token)
        .json(json!({ "outcome": "advance" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": done, "stage": "done", "status": "done" } }));

    vec![brief, spec, tasks, review, test, done]
}

/// Done-checklist item 1 — the full pipeline runs end-to-end: the chain ends
/// with six tickets in stage order, every predecessor closed, and the Done
/// ticket terminal with its database id surfaced (ticket-lifecycle R5/R6).
#[laravel::test]
async fn the_full_chain_runs_end_to_end_from_brief_to_done(app: Application) {
    let refs = drive_full_chain(&app, None, 1).await;
    let stages = [
        Stage::Brief,
        Stage::Spec,
        Stage::Tasks,
        Stage::Review,
        Stage::Test,
        Stage::Done,
    ];

    // Chain shape: six tickets, one per stage, in pipeline order...
    let mut tickets = Vec::new();
    for (reference, stage) in refs.iter().zip(stages) {
        let ticket = TicketRepository.find_by_reference(reference).await.unwrap().unwrap();
        assert_eq!(ticket.stage, stage, "{reference} is the {stage:?} ticket");
        tickets.push(ticket);
    }

    // ...every predecessor closed by its successor; Done born terminal.
    for ticket in &tickets[..5] {
        assert_eq!(ticket.status, TicketStatus::Closed, "{} closed", ticket.reference);
    }
    let done = &tickets[5];
    assert!(done.is_terminal());
    assert_eq!(done.status, TicketStatus::Done);

    // The Done ticket's database reference (ticket-lifecycle R6;
    // history-and-event-log R2): surfaced by the ticket read AND at the
    // bottom of the History timeline.
    app.get(format!("/api/tickets/{}", refs[5]))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": refs[5], "db_id": done.db_id } }));
    app.get(format!("/api/tickets/{}/history", refs[5]))
        .await
        .assert_ok()
        .assert_json(json!({ "history": { "database_id": done.db_id } }));

    // Chain graph: consecutive generation/closure edges, a stable origin at
    // the Brief, and a cycle-safe traversal covering every ticket exactly
    // once (pipeline-orchestration R1; ticket-lifecycle R2).
    let graph = ChainRepository.graph().await.unwrap();
    for pair in refs.windows(2) {
        assert_eq!(graph.generated(&pair[0]), [pair[1].clone()]);
        assert_eq!(graph.closed_by(&pair[0]), Some(pair[1].clone()));
        assert_eq!(graph.origin(&pair[1]), Some(refs[0].clone()));
    }
    let walked = graph.traverse(&refs[0]);
    assert_eq!(walked.len(), 6, "the traversal covers the whole chain");
    let mut deduped = walked.clone();
    deduped.dedup();
    assert_eq!(deduped.len(), walked.len(), "no ticket visited twice");

    // Event log: the human gate on the Brief; five closures (the terminal
    // Done never closes); the auto-advance transition rides the `auto`
    // channel (pipeline-orchestration R4); every execution stage trigger is
    // logged with its stage (history-and-event-log R1).
    let brief_events = EventLogService::new().events_for(&refs[0]).await.unwrap();
    assert!(
        brief_events
            .iter()
            .any(|event| event.kind == "human_green_light" && event.actor == "human-UI"),
        "the human green-light gate event is logged"
    );
    assert_eq!(
        brief_events.last().unwrap().kind,
        "ticket_closed",
        "the Brief closes when its Spec generates"
    );
    let all = EventLogService::new().all_events().await.unwrap();
    assert_eq!(
        all.iter().filter(|event| event.kind == "ticket_closed").count(),
        5,
        "every predecessor closes; the terminal Done never does"
    );
    let review_events = EventLogService::new().events_for(&refs[3]).await.unwrap();
    assert!(
        review_events
            .iter()
            .any(|event| event.kind == "ticket_created" && event.actor == "auto"),
        "the auto-advanced Review generation carries the auto channel"
    );
    for stage in ["tasks", "review", "test"] {
        assert!(
            all.iter()
                .any(|event| event.kind == "stage_triggered" && event.stage.as_deref() == Some(stage)),
            "the {stage} execution trigger is logged"
        );
    }
}

/// Done-checklist item 1 (the dual-path half) — the full chain also runs via
/// the agent API path: an equivalent second chain driven with a scoped token
/// produces an identical event-log shape, ONLY the recorded actor differing
/// (api-parity R2). The auto-advance transition records `auto` on BOTH sides
/// — it is not the request channel — so the actor attribution is checked per
/// side rather than with the uniform-actor harness assertion.
#[laravel::test]
async fn the_full_chain_via_the_agent_path_produces_identical_events(app: Application) {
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

    // Chain A — the UI path (no token ⇒ HumanUi): KB-1..KB-6.
    let chain_a = drive_full_chain(&app, None, 1).await;
    // Chain B — the agent API path (scoped token ⇒ KanByte agent): KB-7..KB-12.
    let chain_b = drive_full_chain(&app, Some(AGENT_TOKEN), 7).await;

    let all = EventLogService::new().all_events().await.unwrap();
    let events_a = parity::chain_events(&all, &chain_a);
    let events_b = parity::chain_events(&all, &chain_b);
    assert!(!events_a.is_empty());
    assert_eq!(events_a.len(), events_b.len(), "both chains log the same event count");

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
    let snapshots_a = parity::ticket_snapshots(&chain_a).await;
    let snapshots_b = parity::ticket_snapshots(&chain_b).await;
    assert_eq!(snapshots_a, snapshots_b);
}
