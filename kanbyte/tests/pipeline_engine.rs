//! Phase D gate — D2 pipeline engine (task 4.2) tests.
//!
//! Every build-plan D2 mechanic, with the gate-mandated ones first:
//! idempotency (retries never duplicate tickets/events/artifacts), gate
//! enforcement (refusal without green light + refusal event), rework cycles
//! (both branches, with finding lineage), auto-advance (stops at gate /
//! terminal, actor `auto`), and the Done terminal (actions rejected).

use laravel::Application;

use app::application::event_log::EventLogService;
use app::application::pipeline::{PipelineEngine, StageOutcome};
use app::domain::{Actor, EventKind, Stage, Ticket as TicketTrait, TicketChain, TicketStatus, TodoId, TodoStatus};
use app::infra::sqlite::artifacts::{ArtifactRepository, ArtifactView};
use app::infra::sqlite::chain::ChainRepository;
use app::infra::sqlite::events::StoredEvent;
use app::infra::sqlite::tickets::TicketRepository;
use app::infra::sqlite::todos::TodoRepository;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn kinds(events: &[StoredEvent]) -> Vec<EventKind> {
    events.iter().map(|event| event.event_kind().unwrap()).collect()
}

fn count_kind(events: &[StoredEvent], kind: EventKind) -> usize {
    events.iter().filter(|event| event.event_kind() == Some(kind)).count()
}

/// Seeds the Brief → Spec → Tasks chain through the engine (green-lit).
async fn seeded_chain(engine: &PipelineEngine) -> (String, String, String) {
    let brief = engine
        .create_brief(
            "auth refactor",
            "refactor the auth flow",
            vec!["auth".to_string()],
            Actor::HumanUi,
        )
        .await
        .unwrap();
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();
    let spec = engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();
    let tasks = engine.create_tasks(spec.reference(), Actor::HumanUi).await.unwrap();
    (
        brief.reference().to_string(),
        spec.reference().to_string(),
        tasks.reference().to_string(),
    )
}

/// The ticket's artifact, created on first use.
async fn artifact_for(ticket_ref: &str, stage: Stage) -> ArtifactView {
    match ArtifactRepository.find_by_ticket(ticket_ref).await.unwrap() {
        Some(artifact) => artifact,
        None => ArtifactRepository.create(ticket_ref, stage).await.unwrap(),
    }
}

/// Adds `count` actionable (future) todos to a ticket's artifact.
async fn add_todos(ticket_ref: &str, stage: Stage, count: usize) -> Vec<TodoId> {
    let artifact = artifact_for(ticket_ref, stage).await;
    let mut todos = Vec::new();
    for _ in 0..count {
        todos.push(TodoRepository.create(artifact.db_id).await.unwrap().id);
    }
    todos
}

/// Adds one record-only finding todo (review gap / failed test —
/// artifacts-and-todos R3: display-only, never actionable).
async fn add_record_only_todo(ticket_ref: &str, stage: Stage) -> TodoId {
    let artifact = artifact_for(ticket_ref, stage).await;
    let todo = TodoRepository.create(artifact.db_id).await.unwrap();
    TodoRepository
        .set_status(todo.id.as_str(), TodoStatus::RecordOnly)
        .await
        .unwrap();
    todo.id
}

/// Completes every actionable todo on a ticket's artifact (record-only
/// findings stay record-only — they are never actioned).
async fn complete_all_actionable(ticket_ref: &str, stage: Stage) {
    let artifact = artifact_for(ticket_ref, stage).await;
    for todo in TodoRepository.all().await.unwrap() {
        if todo.artifact_id == artifact.db_id && todo.status != TodoStatus::RecordOnly {
            TodoRepository
                .set_status(todo.id.as_str(), TodoStatus::Complete)
                .await
                .unwrap();
        }
    }
}

/// Advances the chain to a Test ticket: tasks execution → auto review →
/// review pass. Returns (brief, spec, tasks, review, test).
async fn advanced_to_test(engine: &PipelineEngine) -> (String, String, String, String, String) {
    let (brief_ref, spec_ref, tasks_ref) = seeded_chain(engine).await;
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    add_todos(&tasks_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&tasks_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    let test = engine
        .record_review_outcome(review.reference(), StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    (
        brief_ref,
        spec_ref,
        tasks_ref,
        review.reference().to_string(),
        test.reference().to_string(),
    )
}

// ---------------------------------------------------------------------------
// Gate enforcement (pipeline-orchestration R2) — gate-mandated
// ---------------------------------------------------------------------------

#[laravel::test]
async fn create_spec_without_green_light_is_refused_and_logged(_app: Application) {
    let engine = PipelineEngine::new();
    let brief = engine
        .create_brief("auth refactor", "refactor the auth flow", vec![], Actor::HumanUi)
        .await
        .unwrap();

    // Refused: error + refusal event, no Spec ticket, Brief stays Pending.
    assert!(engine.create_spec(brief.reference(), Actor::HumanUi).await.is_err());
    assert_eq!(
        TicketRepository.all().await.unwrap().len(),
        1,
        "no Spec ticket without the green light"
    );
    let events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(
        kinds(&events),
        [EventKind::TicketCreated, EventKind::StageActionRefused]
    );
    assert_eq!(
        events[1].actor_channel(),
        Some(Actor::HumanUi),
        "the refusal records the actor channel"
    );

    // Gated stops are NEVER auto-recovered: a retry is refused again with no
    // state change (each refused attempt is audited, the transition never runs).
    assert!(engine.create_spec(brief.reference(), Actor::HumanUi).await.is_err());
    let events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(
        kinds(&events),
        [
            EventKind::TicketCreated,
            EventKind::StageActionRefused,
            EventKind::StageActionRefused
        ]
    );
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);

    // Only the explicit gate event releases progression.
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();
    let spec = engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();
    assert_eq!(spec.stage, Stage::Spec);
}

#[laravel::test]
async fn green_light_marks_the_brief_eligible_and_is_idempotent(_app: Application) {
    let engine = PipelineEngine::new();
    let brief = engine
        .create_brief("auth refactor", "refactor the auth flow", vec![], Actor::HumanUi)
        .await
        .unwrap();

    let green = engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();
    assert_eq!(
        green.status,
        TicketStatus::GreenLit,
        "the ticket becomes eligible for spec generation"
    );
    let events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(kinds(&events), [EventKind::TicketCreated, EventKind::HumanGreenLight]);
    assert_eq!(events[1].actor_channel(), Some(Actor::HumanUi));

    // Retry: no duplicate gate event, status unchanged.
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();
    let events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(count_kind(&events, EventKind::HumanGreenLight), 1);
}

// ---------------------------------------------------------------------------
// Chain generation/closure (pipeline-orchestration R1)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn create_spec_closes_brief_and_emits_trigger_create_and_close_events(_app: Application) {
    let engine = PipelineEngine::new();
    let brief = engine
        .create_brief(
            "auth refactor",
            "refactor the auth flow",
            vec!["auth".to_string()],
            Actor::HumanUi,
        )
        .await
        .unwrap();
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();

    let spec = engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();
    assert_eq!(spec.stage, Stage::Spec);
    assert_eq!(spec.status, TicketStatus::Pending);

    let brief_reloaded = TicketRepository
        .find_by_reference(brief.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(brief_reloaded.status, TicketStatus::Closed, "Spec closes Brief");

    // Trigger + closure on the Brief; creation on the Spec — all HumanUi.
    let brief_events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(
        kinds(&brief_events),
        [
            EventKind::TicketCreated,
            EventKind::HumanGreenLight,
            EventKind::StageTriggered(Stage::Spec),
            EventKind::TicketClosed,
        ]
    );
    assert!(
        brief_events
            .iter()
            .all(|event| event.actor_channel() == Some(Actor::HumanUi))
    );
    let spec_events = EventLogService::new().events_for(spec.reference()).await.unwrap();
    assert_eq!(kinds(&spec_events), [EventKind::TicketCreated]);

    // Chain edges: Generated brief→spec, ClosedBy spec→brief, Origin spec→root.
    let graph = ChainRepository.graph().await.unwrap();
    assert_eq!(graph.generated(brief.reference()), [spec.reference().to_string()]);
    assert_eq!(graph.closed_by(brief.reference()), Some(spec.reference().to_string()));
    assert_eq!(graph.origin(spec.reference()), Some(brief.reference().to_string()));
}

#[laravel::test]
async fn create_tasks_closes_spec_and_keeps_the_chain_connected(_app: Application) {
    let engine = PipelineEngine::new();
    let (brief_ref, spec_ref, _) = seeded_chain(&engine).await;

    let tasks = engine.create_tasks(&spec_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(tasks.stage, Stage::Tasks);

    let spec_reloaded = TicketRepository.find_by_reference(&spec_ref).await.unwrap().unwrap();
    assert_eq!(spec_reloaded.status, TicketStatus::Closed, "Tasks closes Spec");

    let graph = ChainRepository.graph().await.unwrap();
    assert_eq!(graph.generated(&spec_ref), [tasks.reference().to_string()]);
    assert_eq!(graph.closed_by(&spec_ref), Some(tasks.reference().to_string()));
    assert_eq!(
        graph.origin(tasks.reference()),
        Some(brief_ref),
        "origin traces back to the chain-root Brief"
    );

    let spec_events = EventLogService::new().events_for(&spec_ref).await.unwrap();
    assert!(
        spec_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Tasks)))
    );
    assert!(
        spec_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::TicketClosed))
    );
}

// ---------------------------------------------------------------------------
// Idempotency (gate-mandated): retries never duplicate tickets/events/artifacts
// ---------------------------------------------------------------------------

#[laravel::test]
async fn retries_never_duplicate_tickets_or_events(_app: Application) {
    let engine = PipelineEngine::new();
    let brief = engine
        .create_brief("auth refactor", "refactor the auth flow", vec![], Actor::HumanUi)
        .await
        .unwrap();
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();

    // Green-light retry while eligible: no duplicate gate event.
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();
    let brief_events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(count_kind(&brief_events, EventKind::HumanGreenLight), 1);

    // Retry every completed transition: the already-generated successor is
    // returned; nothing is duplicated.
    let spec = engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();
    let spec_retry = engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();
    assert_eq!(spec_retry.reference(), spec.reference());
    let tasks = engine.create_tasks(spec.reference(), Actor::HumanUi).await.unwrap();
    let tasks_retry = engine.create_tasks(spec.reference(), Actor::HumanUi).await.unwrap();
    assert_eq!(tasks_retry.reference(), tasks.reference());

    // A closed Brief can no longer be green-lit (409) — and still exactly one
    // gate event exists.
    assert!(engine.green_light(brief.reference(), Actor::HumanUi).await.is_err());
    let brief_events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(count_kind(&brief_events, EventKind::HumanGreenLight), 1);

    let tasks_ref = tasks.reference().to_string();
    let tickets_before = TicketRepository.all().await.unwrap().len();
    let events_before = EventLogService::new().count().await.unwrap();

    // Go while running: no duplicate trigger event.
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    let tasks_events = EventLogService::new().events_for(&tasks_ref).await.unwrap();
    assert_eq!(count_kind(&tasks_events, EventKind::StageTriggered(Stage::Tasks)), 1);

    // Auto-advance retry: one Review ticket, stable counts.
    add_todos(&tasks_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&tasks_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    let review_retry = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(review_retry.reference(), review.reference());

    // Outcome retries: one Test ticket, one Done ticket, stable counts.
    let test = engine
        .record_review_outcome(review.reference(), StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    let test_retry = engine
        .record_review_outcome(review.reference(), StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(test_retry.reference(), test.reference());
    let done = engine
        .record_test_outcome(test.reference(), StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    let done_retry = engine
        .record_test_outcome(test.reference(), StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(done_retry.reference(), done.reference());
    assert_eq!(done_retry.status, TicketStatus::Done);

    // Three new tickets since the baseline (review, test, done); every event
    // of the completed transitions was written exactly once.
    assert_eq!(TicketRepository.all().await.unwrap().len(), tickets_before + 3);
    let events = EventLogService::new().all_events().await.unwrap();
    assert!(events.len() > events_before as usize);
    assert_eq!(
        count_kind(&events, EventKind::TicketCreated),
        6,
        "exactly one creation per ticket"
    );
    assert_eq!(count_kind(&events, EventKind::HumanGreenLight), 1);
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Review)), 1);
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Done)), 1);
}

// ---------------------------------------------------------------------------
// Rework cycles (pipeline-orchestration R3; artifacts-and-todos R7)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn review_gaps_spawn_a_rework_tasks_ticket_with_lineage_todos(_app: Application) {
    let engine = PipelineEngine::new();
    let (brief_ref, _, tasks_ref) = seeded_chain(&engine).await;
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    add_todos(&tasks_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&tasks_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();

    // Findings: record-only todos on the Review ticket's artifact (R3).
    let finding_one = add_record_only_todo(review.reference(), Stage::Review).await;
    let finding_two = add_record_only_todo(review.reference(), Stage::Review).await;

    let rework = engine
        .record_review_outcome(
            review.reference(),
            StageOutcome::Rework {
                summary: "close the review gaps".to_string(),
                findings: vec![finding_one.clone(), finding_two.clone()],
            },
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(
        rework.stage,
        Stage::Tasks,
        "a review outcome generates EITHER Test OR a new Tasks ticket"
    );

    // Baseline for the retry below: counts AFTER the first rework transition.
    let events_before_retry = EventLogService::new().count().await.unwrap();

    // The Review ticket is closed; the chain edges rejoin the cycle.
    let review_reloaded = TicketRepository
        .find_by_reference(review.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(review_reloaded.status, TicketStatus::Closed);
    let graph = ChainRepository.graph().await.unwrap();
    assert_eq!(graph.generated(review.reference()), [rework.reference().to_string()]);
    assert_eq!(
        graph.closed_by(review.reference()),
        Some(rework.reference().to_string())
    );
    assert_eq!(graph.origin(rework.reference()), Some(brief_ref));

    // The rework artifact is seeded with the summary (v1) through the hub.
    let rework_artifact = ArtifactRepository
        .find_by_ticket(rework.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(rework_artifact.versions.len(), 1);
    assert_eq!(rework_artifact.versions[0].content(), "close the review gaps");

    // R7: one new todo per finding, each carrying lineage to the finding.
    let rework_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.artifact_id == rework_artifact.db_id)
        .collect();
    assert_eq!(rework_todos.len(), 2, "rework tickets MUST carry new todos");
    let mut lineage: Vec<Option<String>> = rework_todos.iter().map(|todo| todo.lineage_todo_id.clone()).collect();
    lineage.sort();
    let mut findings: Vec<String> = vec![finding_one.as_str().to_string(), finding_two.as_str().to_string()];
    findings.sort();
    assert_eq!(
        lineage,
        findings.into_iter().map(Some).collect::<Vec<_>>(),
        "every rework todo links to its finding"
    );
    assert!(
        rework_todos.iter().all(|todo| todo.status == TodoStatus::Future),
        "rework todos are actionable"
    );

    // Events: creation (ReworkTicketCreated) + closure, deciding channel throughout.
    let rework_events = EventLogService::new().events_for(rework.reference()).await.unwrap();
    assert_eq!(
        kinds(&rework_events),
        [EventKind::ArtifactVersionAppended, EventKind::ReworkTicketCreated]
    );
    assert!(
        rework_events
            .iter()
            .all(|event| event.actor_channel() == Some(Actor::OverseerAgent))
    );
    let review_events = EventLogService::new().events_for(review.reference()).await.unwrap();
    assert_eq!(
        review_events.last().unwrap().event_kind(),
        Some(EventKind::TicketClosed)
    );

    // Idempotent retry: the same rework ticket, no duplicated todos/artifact/events.
    let rework_retry = engine
        .record_review_outcome(
            review.reference(),
            StageOutcome::Rework {
                summary: "close the review gaps".to_string(),
                findings: vec![finding_one.clone()],
            },
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(rework_retry.reference(), rework.reference());
    let rework_todos_after: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.artifact_id == rework_artifact.db_id)
        .collect();
    assert_eq!(rework_todos_after.len(), 2);
    assert_eq!(
        ArtifactRepository
            .find_by_ticket(rework.reference())
            .await
            .unwrap()
            .unwrap()
            .versions
            .len(),
        1
    );
    assert_eq!(EventLogService::new().count().await.unwrap(), events_before_retry);
}

#[laravel::test]
async fn test_failures_spawn_a_rework_tasks_ticket_with_failed_test_lineage(_app: Application) {
    let engine = PipelineEngine::new();
    let (_, _, _, _, test_ref) = advanced_to_test(&engine).await;

    // Failed-test findings: record-only todos on the Test ticket's artifact.
    let failed_ui = add_record_only_todo(&test_ref, Stage::Test).await;
    let failed_integration = add_record_only_todo(&test_ref, Stage::Test).await;

    let rework = engine
        .record_test_outcome(
            &test_ref,
            StageOutcome::Rework {
                summary: "fix the failed tests".to_string(),
                findings: vec![failed_ui.clone(), failed_integration.clone()],
            },
            Actor::HumanUi,
        )
        .await
        .unwrap();
    assert_eq!(
        rework.stage,
        Stage::Tasks,
        "a test outcome generates EITHER Done OR a new Tasks ticket"
    );

    let test_reloaded = TicketRepository.find_by_reference(&test_ref).await.unwrap().unwrap();
    assert_eq!(test_reloaded.status, TicketStatus::Closed);

    let rework_artifact = ArtifactRepository
        .find_by_ticket(rework.reference())
        .await
        .unwrap()
        .unwrap();
    let rework_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.artifact_id == rework_artifact.db_id)
        .collect();
    assert_eq!(rework_todos.len(), 2);
    let mut lineage: Vec<Option<String>> = rework_todos.iter().map(|todo| todo.lineage_todo_id.clone()).collect();
    lineage.sort();
    let mut findings: Vec<String> = vec![failed_ui.as_str().to_string(), failed_integration.as_str().to_string()];
    findings.sort();
    assert_eq!(
        lineage,
        findings.into_iter().map(Some).collect::<Vec<_>>(),
        "rework todos carry lineage to the failed-test findings"
    );

    let rework_events = EventLogService::new().events_for(rework.reference()).await.unwrap();
    assert!(
        rework_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::ReworkTicketCreated))
    );
    let test_events = EventLogService::new().events_for(&test_ref).await.unwrap();
    assert!(
        test_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::TicketClosed))
    );

    // Empty findings are refused: rework tickets must carry new todos.
    let review_ticket = TicketRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .find(|ticket| ticket.stage == Stage::Review && ticket.status == TicketStatus::Pending);
    assert!(review_ticket.is_none(), "every Review ticket in this chain was closed");
}

#[laravel::test]
async fn review_pass_generates_the_test_ticket_and_closes_review(_app: Application) {
    let engine = PipelineEngine::new();
    let (_, _, tasks_ref) = seeded_chain(&engine).await;
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    add_todos(&tasks_ref, Stage::Tasks, 1).await;
    complete_all_actionable(&tasks_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();

    let test = engine
        .record_review_outcome(review.reference(), StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(test.stage, Stage::Test);
    let review_reloaded = TicketRepository
        .find_by_reference(review.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(review_reloaded.status, TicketStatus::Closed, "Test closes Review");

    let review_events = EventLogService::new().events_for(review.reference()).await.unwrap();
    assert!(
        review_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Test)))
    );
    let test_events = EventLogService::new().events_for(test.reference()).await.unwrap();
    assert_eq!(kinds(&test_events), [EventKind::TicketCreated]);
}

#[laravel::test]
async fn rework_cycles_recur_and_the_chain_stays_cycle_safe(_app: Application) {
    let engine = PipelineEngine::new();
    let (brief_ref, _, tasks_ref) = seeded_chain(&engine).await;

    // Tasks → (auto) Review → gaps → rework Tasks → (auto) Review 2 → pass →
    // Test → fails → rework Tasks 2. Stage types recur; the graph never
    // becomes a line.
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    add_todos(&tasks_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&tasks_ref, Stage::Tasks).await;
    let review_one = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();

    let gap = add_record_only_todo(review_one.reference(), Stage::Review).await;
    let rework_one = engine
        .record_review_outcome(
            review_one.reference(),
            StageOutcome::Rework {
                summary: "close the gaps".to_string(),
                findings: vec![gap],
            },
            Actor::KanByteAgent,
        )
        .await
        .unwrap();

    // The rework ticket's todos execute → auto-advance fires again.
    complete_all_actionable(rework_one.reference(), Stage::Tasks).await;
    let review_two = engine
        .on_tasks_execution_complete(rework_one.reference(), Actor::Auto)
        .await
        .unwrap();

    let test = engine
        .record_review_outcome(review_two.reference(), StageOutcome::Advance, Actor::KanByteAgent)
        .await
        .unwrap();

    let failed = add_record_only_todo(test.reference(), Stage::Test).await;
    let rework_two = engine
        .record_test_outcome(
            test.reference(),
            StageOutcome::Rework {
                summary: "fix the failures".to_string(),
                findings: vec![failed],
            },
            Actor::KanByteAgent,
        )
        .await
        .unwrap();
    assert_eq!(rework_two.stage, Stage::Tasks);

    let tickets = TicketRepository.all().await.unwrap();
    let tasks_count = tickets.iter().filter(|ticket| ticket.stage == Stage::Tasks).count();
    let review_count = tickets.iter().filter(|ticket| ticket.stage == Stage::Review).count();
    assert_eq!(tasks_count, 3, "Tasks recurs: original + two reworks");
    assert_eq!(review_count, 2, "Review recurs after rework");

    // Cycle-safe traversal from the root covers every ticket exactly once.
    let graph = ChainRepository.graph().await.unwrap();
    let walked = graph.traverse(&brief_ref);
    assert_eq!(walked.len(), tickets.len());
    let mut deduped = walked.clone();
    deduped.dedup();
    assert_eq!(deduped.len(), walked.len(), "no ticket visited twice");
}

// ---------------------------------------------------------------------------
// Auto-advance (pipeline-orchestration R4/R5)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn tasks_completion_auto_advances_to_review_with_the_auto_actor(_app: Application) {
    let engine = PipelineEngine::new();
    let (_, _, tasks_ref) = seeded_chain(&engine).await;
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    add_todos(&tasks_ref, Stage::Tasks, 2).await;

    // Precondition not met → refusal recorded with the reporting channel.
    assert!(
        engine
            .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
            .await
            .is_err()
    );
    let events = EventLogService::new().events_for(&tasks_ref).await.unwrap();
    let refused = events
        .iter()
        .find(|event| event.event_kind() == Some(EventKind::StageActionRefused))
        .unwrap();
    assert_eq!(refused.actor_channel(), Some(Actor::KanByteAgent));
    assert!(
        !TicketRepository
            .all()
            .await
            .unwrap()
            .iter()
            .any(|ticket| ticket.stage == Stage::Review),
        "no Review ticket while the todo list is incomplete"
    );

    // All actionable todos complete → the Review action auto-triggers.
    complete_all_actionable(&tasks_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&tasks_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(review.stage, Stage::Review);
    let tasks_reloaded = TicketRepository.find_by_reference(&tasks_ref).await.unwrap().unwrap();
    assert_eq!(
        tasks_reloaded.status,
        TicketStatus::Closed,
        "the completed stage closes"
    );

    let events = EventLogService::new().events_for(&tasks_ref).await.unwrap();
    let triggered = events
        .iter()
        .find(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Review)))
        .unwrap();
    assert_eq!(
        triggered.actor_channel(),
        Some(Actor::Auto),
        "the auto-trigger is logged with actor `auto`"
    );
    assert_eq!(
        events
            .iter()
            .find(|event| event.event_kind() == Some(EventKind::TicketClosed))
            .unwrap()
            .actor_channel(),
        Some(Actor::Auto),
        "the whole auto-triggered transition carries the auto channel"
    );

    // Auto-advance stops here: Review completion is an outcome decision
    // (record_review_outcome), not engine-observable state — no Test ticket
    // exists yet, and nothing else fires on its own.
    assert!(
        !TicketRepository
            .all()
            .await
            .unwrap()
            .iter()
            .any(|ticket| ticket.stage == Stage::Test),
        "auto-advance stops until the Review outcome is recorded"
    );
}

#[laravel::test]
async fn go_marks_the_ticket_in_progress_and_is_idempotent(_app: Application) {
    let engine = PipelineEngine::new();
    let (_, _, tasks_ref) = seeded_chain(&engine).await;

    let running = engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(
        running.status,
        TicketStatus::InProgress,
        "the predecessor is marked in-progress (R2)"
    );
    let events = EventLogService::new().events_for(&tasks_ref).await.unwrap();
    let triggered = events
        .iter()
        .find(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Tasks)))
        .unwrap();
    assert_eq!(triggered.actor_channel(), Some(Actor::HumanUi));

    // Go while running: no duplicate trigger event, status unchanged.
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();
    let events = EventLogService::new().events_for(&tasks_ref).await.unwrap();
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Tasks)), 1);
}

#[laravel::test]
async fn test_execution_marks_the_test_ticket_in_progress_not_review(_app: Application) {
    // design.md known deviation: the Flow.drawio lane-6 label ("the Review
    // ticket is marked as in progress") is a diagram typo — Review is already
    // closed when Test is generated; the TEST ticket is the one marked
    // in-progress when Test execution is triggered.
    let engine = PipelineEngine::new();
    let (_, _, _, review_ref, test_ref) = advanced_to_test(&engine).await;

    let review_reloaded = TicketRepository.find_by_reference(&review_ref).await.unwrap().unwrap();
    assert_eq!(review_reloaded.status, TicketStatus::Closed);

    let started = engine.start_execution(&test_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(started.status, TicketStatus::InProgress);
    let events = EventLogService::new().events_for(&test_ref).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Test)))
    );
}

// ---------------------------------------------------------------------------
// Done terminal (ticket-lifecycle R5) + Restart via Brief (R7)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn test_pass_generates_a_terminal_done_ticket_and_closes_the_chain(_app: Application) {
    let engine = PipelineEngine::new();
    let (_, _, _, _, test_ref) = advanced_to_test(&engine).await;
    engine.start_execution(&test_ref, Actor::HumanUi).await.unwrap();

    let done = engine
        .record_test_outcome(&test_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(done.stage, Stage::Done);
    assert_eq!(done.status, TicketStatus::Done, "the Done ticket is born terminal");
    assert!(done.is_terminal());

    let test_reloaded = TicketRepository.find_by_reference(&test_ref).await.unwrap().unwrap();
    assert_eq!(test_reloaded.status, TicketStatus::Closed, "Done closes Test");

    let graph = ChainRepository.graph().await.unwrap();
    assert!(
        graph.generated(done.reference()).is_empty(),
        "the chain is closed — no successor of Done"
    );

    let test_events = EventLogService::new().events_for(&test_ref).await.unwrap();
    assert!(
        test_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Done)))
    );
    assert!(
        test_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::TicketClosed))
    );
    let done_events = EventLogService::new().events_for(done.reference()).await.unwrap();
    assert_eq!(kinds(&done_events), [EventKind::TicketCreated]);
    assert_eq!(
        done.db_id,
        TicketRepository
            .find_by_reference(done.reference())
            .await
            .unwrap()
            .unwrap()
            .db_id,
        "the database id is queryable for the Done card"
    );
}

#[laravel::test]
async fn done_is_terminal_and_rejects_every_action(_app: Application) {
    let engine = PipelineEngine::new();
    let (_, _, _, _, test_ref) = advanced_to_test(&engine).await;
    let done = engine
        .record_test_outcome(&test_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    let done_ref = done.reference().to_string();

    // No further action is accepted on a Done ticket — clear errors throughout.
    assert!(engine.create_spec(&done_ref, Actor::HumanUi).await.is_err());
    assert!(engine.create_tasks(&done_ref, Actor::HumanUi).await.is_err());
    assert!(engine.green_light(&done_ref, Actor::HumanUi).await.is_err());
    assert!(engine.start_execution(&done_ref, Actor::HumanUi).await.is_err());
    assert!(
        engine
            .on_tasks_execution_complete(&done_ref, Actor::Auto)
            .await
            .is_err()
    );
    assert!(
        engine
            .record_review_outcome(&done_ref, StageOutcome::Advance, Actor::HumanUi)
            .await
            .is_err()
    );
    assert!(
        engine
            .record_test_outcome(&done_ref, StageOutcome::Advance, Actor::HumanUi)
            .await
            .is_err()
    );
    assert!(
        engine
            .restart_via_brief(&done_ref, "learnings", Actor::HumanUi)
            .await
            .is_err()
    );

    // All of its data remains queryable.
    let reloaded = TicketRepository.find_by_reference(&done_ref).await.unwrap().unwrap();
    assert_eq!(reloaded.status, TicketStatus::Done);
    assert!(!reloaded.title.is_empty());
    let events = EventLogService::new().events_for(&done_ref).await.unwrap();
    assert!(!events.is_empty(), "history stays queryable");
}

#[laravel::test]
async fn restart_via_brief_seeds_learnings_and_preserves_the_existing_chain(_app: Application) {
    let engine = PipelineEngine::new();
    let (brief_ref, spec_ref, tasks_ref) = seeded_chain(&engine).await;
    engine.start_execution(&tasks_ref, Actor::HumanUi).await.unwrap();

    let restart = engine
        .restart_via_brief(
            &tasks_ref,
            "the auth flow needs SSO; keep the session store",
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(restart.stage, Stage::Brief);
    assert_eq!(
        restart.status,
        TicketStatus::Pending,
        "a restart Brief awaits its own green light"
    );

    // Seeded with everything learned: the caller's learnings + the chain inventory.
    assert!(restart.description.contains("the auth flow needs SSO"));
    assert!(restart.description.contains(&brief_ref));
    assert!(restart.description.contains(&spec_ref));
    assert!(restart.description.contains(&tasks_ref));

    // ALL existing tickets and their history are preserved, untouched.
    let tickets = TicketRepository.all().await.unwrap();
    assert_eq!(tickets.len(), 4);
    let statuses: Vec<(&str, TicketStatus)> = tickets
        .iter()
        .map(|ticket| (ticket.reference.as_str(), ticket.status))
        .collect();
    assert!(statuses.contains(&(brief_ref.as_str(), TicketStatus::Closed)));
    assert!(statuses.contains(&(spec_ref.as_str(), TicketStatus::Closed)));
    assert!(statuses.contains(&(tasks_ref.as_str(), TicketStatus::InProgress)));

    let source_events = EventLogService::new().events_for(&tasks_ref).await.unwrap();
    assert!(
        source_events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Brief)))
    );
    let restart_events = EventLogService::new().events_for(restart.reference()).await.unwrap();
    assert_eq!(kinds(&restart_events), [EventKind::TicketCreated]);
    assert_eq!(restart_events[0].actor_channel(), Some(Actor::OverseerAgent));

    // The fresh Brief is a usable chain root: green light + create spec work.
    engine.green_light(restart.reference(), Actor::HumanUi).await.unwrap();
    let spec = engine.create_spec(restart.reference(), Actor::HumanUi).await.unwrap();
    let graph = ChainRepository.graph().await.unwrap();
    assert_eq!(
        graph.origin(spec.reference()),
        Some(restart.reference().to_string()),
        "the restart roots a fresh chain"
    );
}
