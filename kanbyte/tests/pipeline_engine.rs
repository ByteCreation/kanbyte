//! Phase D gate — D2 pipeline engine (task 4.2) tests, single-ticket
//! lifecycle.
//!
//! Every build-plan D2 mechanic, with the gate-mandated ones first:
//! idempotency (retries never duplicate transitions/events/artifacts), gate
//! enforcement (refusal without green light + refusal event), rework cycles
//! (both branches, with finding lineage, stepping the SAME ticket back),
//! auto-advance (stops at gate / terminal, actor `auto`), and the Done
//! terminal (actions rejected). In-place advancement: one reference walks
//! Brief→Spec→Tasks→Review→Test→Done — no successor tickets, no closures.

use laravel::Application;

use app::application::event_log::EventLogService;
use app::application::pipeline::{PipelineEngine, StageOutcome};
use app::domain::{Actor, EventKind, Stage, Ticket as TicketTrait, TicketStatus, TodoId, TodoStatus};
use app::infra::sqlite::artifacts::{ArtifactRepository, ArtifactView};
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

/// Seeds the one ticket through Brief → Spec → Tasks (green-lit) IN PLACE.
/// Returns the ticket's reference (the chain model's three references collapse
/// into one).
async fn seeded_ticket(engine: &PipelineEngine) -> String {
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
    engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();
    let tasks = engine.create_tasks(brief.reference(), Actor::HumanUi).await.unwrap();
    tasks.reference().to_string()
}

/// The ticket's `stage` artifact, created on first use (a ticket owns one
/// artifact per stage; they accumulate as it advances).
async fn artifact_for(ticket_ref: &str, stage: Stage) -> ArtifactView {
    match ArtifactRepository
        .find_by_ticket_and_stage(ticket_ref, stage)
        .await
        .unwrap()
    {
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

/// Advances the one ticket to the Test stage: tasks execution → auto review →
/// review pass, all in place. Returns the ticket's reference.
async fn advanced_to_test(engine: &PipelineEngine) -> String {
    let ticket_ref = seeded_ticket(engine).await;
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    add_todos(&ticket_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    engine
        .record_review_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    ticket_ref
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

    // Refused: error + refusal event, the ticket stays Brief, no second ticket.
    assert!(engine.create_spec(brief.reference(), Actor::HumanUi).await.is_err());
    assert_eq!(
        TicketRepository.all().await.unwrap().len(),
        1,
        "no advancement without the green light"
    );
    let reloaded = TicketRepository
        .find_by_reference(brief.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reloaded.stage, Stage::Brief);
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
    assert_eq!(spec.reference(), brief.reference(), "the SAME ticket advances");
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
// In-place stage advancement (pipeline-orchestration: stage advancement is
// in place — no successor, no closure, no chain edge)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn create_spec_advances_the_ticket_in_place_and_emits_the_trigger_event(_app: Application) {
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
    assert_eq!(spec.reference(), brief.reference(), "no successor is minted");
    assert_eq!(spec.stage, Stage::Spec);
    assert_eq!(spec.status, TicketStatus::Pending);

    // The same ticket moved stage — nothing was closed, no second ticket exists.
    let reloaded = TicketRepository
        .find_by_reference(brief.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reloaded.stage, Stage::Spec);
    assert_eq!(reloaded.status, TicketStatus::Pending);
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);

    // The trigger event lands on the ticket's own history — all HumanUi.
    let events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert_eq!(
        kinds(&events),
        [
            EventKind::TicketCreated,
            EventKind::HumanGreenLight,
            EventKind::StageTriggered(Stage::Spec),
        ]
    );
    assert!(events.iter().all(|event| event.actor_channel() == Some(Actor::HumanUi)));
}

#[laravel::test]
async fn create_tasks_advances_in_place_on_the_same_ticket(_app: Application) {
    let engine = PipelineEngine::new();
    let brief = engine
        .create_brief("auth refactor", "refactor the auth flow", vec![], Actor::HumanUi)
        .await
        .unwrap();
    engine.green_light(brief.reference(), Actor::HumanUi).await.unwrap();
    engine.create_spec(brief.reference(), Actor::HumanUi).await.unwrap();

    let tasks = engine.create_tasks(brief.reference(), Actor::HumanUi).await.unwrap();
    assert_eq!(tasks.reference(), brief.reference());
    assert_eq!(tasks.stage, Stage::Tasks);

    let reloaded = TicketRepository
        .find_by_reference(brief.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reloaded.stage, Stage::Tasks);
    assert_eq!(reloaded.status, TicketStatus::Pending);
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);

    let events = EventLogService::new().events_for(brief.reference()).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Tasks)))
    );
}

// ---------------------------------------------------------------------------
// Idempotency (gate-mandated): retries never duplicate transitions/events/
// artifacts — the stage-position check ("already at or past this stage?")
// ---------------------------------------------------------------------------

#[laravel::test]
async fn retries_never_duplicate_transitions_or_events(_app: Application) {
    let engine = PipelineEngine::new();
    let brief = engine
        .create_brief("auth refactor", "refactor the auth flow", vec![], Actor::HumanUi)
        .await
        .unwrap();
    let ticket_ref = brief.reference().to_string();
    engine.green_light(&ticket_ref, Actor::HumanUi).await.unwrap();

    // Green-light retry while eligible: no duplicate gate event.
    engine.green_light(&ticket_ref, Actor::HumanUi).await.unwrap();
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert_eq!(count_kind(&events, EventKind::HumanGreenLight), 1);

    // Retry every completed forward transition: the ticket is already at (or
    // past) the stage, so the retry returns it unchanged.
    let spec = engine.create_spec(&ticket_ref, Actor::HumanUi).await.unwrap();
    let spec_retry = engine.create_spec(&ticket_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(spec_retry.stage, spec.stage);
    let tasks = engine.create_tasks(&ticket_ref, Actor::HumanUi).await.unwrap();
    let tasks_retry = engine.create_tasks(&ticket_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(tasks_retry.stage, tasks.stage);
    assert_eq!(
        count_kind(
            &EventLogService::new().events_for(&ticket_ref).await.unwrap(),
            EventKind::StageTriggered(Stage::Tasks)
        ),
        1
    );

    // Once the ticket stands past Brief, green-light is refused (stage gate) —
    // and still exactly one gate event exists.
    assert!(engine.green_light(&ticket_ref, Actor::HumanUi).await.is_err());
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert_eq!(count_kind(&events, EventKind::HumanGreenLight), 1);

    let events_before = EventLogService::new().count().await.unwrap();

    // Go while running: no duplicate trigger event.
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    let tasks_events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert_eq!(count_kind(&tasks_events, EventKind::StageTriggered(Stage::Tasks)), 2);
    // (two: create-tasks advancement + the Go execution trigger — the Go
    // control's own event, fired once despite the retry)

    // Auto-advance retry: one Review advancement, stable counts.
    add_todos(&ticket_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    let review_retry = engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(review_retry.stage, review.stage);
    assert_eq!(
        count_kind(
            &EventLogService::new().all_events().await.unwrap(),
            EventKind::StageTriggered(Stage::Review)
        ),
        1
    );

    // Outcome retry: one Test advancement.
    let test = engine
        .record_review_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    let test_retry = engine
        .record_review_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(test_retry.stage, test.stage);
    assert_eq!(
        count_kind(
            &EventLogService::new().all_events().await.unwrap(),
            EventKind::StageTriggered(Stage::Test)
        ),
        1
    );

    // Done lands terminal — and the retry is REFUSED (Done accepts no action).
    let done = engine
        .record_test_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(done.stage, Stage::Done);
    assert_eq!(done.status, TicketStatus::Done);
    assert!(
        engine
            .record_test_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
            .await
            .is_err()
    );

    // ONE ticket for the whole lifecycle; every event of the completed
    // transitions was written exactly once.
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);
    let events = EventLogService::new().all_events().await.unwrap();
    assert!(events.len() > events_before as usize);
    assert_eq!(
        count_kind(&events, EventKind::TicketCreated),
        1,
        "exactly one creation — the one ticket"
    );
    assert_eq!(count_kind(&events, EventKind::HumanGreenLight), 1);
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Review)), 1);
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Done)), 1);
}

// ---------------------------------------------------------------------------
// Rework cycles (pipeline-orchestration R3; artifacts-and-todos R7)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn review_gaps_step_the_ticket_back_to_tasks_with_lineage_todos(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = seeded_ticket(&engine).await;
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    add_todos(&ticket_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();

    // Findings: record-only todos on the ticket's Review artifact.
    let finding_one = add_record_only_todo(&ticket_ref, Stage::Review).await;
    let finding_two = add_record_only_todo(&ticket_ref, Stage::Review).await;

    let rework = engine
        .record_review_outcome(
            &ticket_ref,
            StageOutcome::Rework {
                summary: "close the review gaps".to_string(),
                findings: vec![finding_one.clone(), finding_two.clone()],
            },
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(
        rework.reference(),
        ticket_ref,
        "a review outcome steps the SAME ticket back — no rework ticket is minted"
    );
    assert_eq!(rework.stage, Stage::Tasks);
    assert_eq!(rework.status, TicketStatus::InProgress);
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);

    // The step-back seeds a fresh Tasks artifact version (the summary) through
    // the hub — the Review stage's artifact history stays on the ticket.
    let tasks_artifact = ArtifactRepository
        .find_by_ticket_and_stage(&ticket_ref, Stage::Tasks)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tasks_artifact.versions.len(), 1);
    assert_eq!(tasks_artifact.versions[0].content(), "close the review gaps");

    // R7: one new todo per finding, each carrying lineage to the finding.
    let new_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.artifact_id == tasks_artifact.db_id && todo.lineage_todo_id.is_some())
        .collect();
    assert_eq!(new_todos.len(), 2, "a stepped-back ticket MUST carry new todos");
    let mut lineage: Vec<Option<String>> = new_todos.iter().map(|todo| todo.lineage_todo_id.clone()).collect();
    lineage.sort();
    let mut findings: Vec<String> = vec![finding_one.as_str().to_string(), finding_two.as_str().to_string()];
    findings.sort();
    assert_eq!(
        lineage,
        findings.into_iter().map(Some).collect::<Vec<_>>(),
        "every rework todo links to its finding"
    );
    assert!(
        new_todos.iter().all(|todo| todo.status == TodoStatus::Future),
        "rework todos are actionable"
    );

    // Events: the deciding channel on the step-back trigger + the seed append;
    // the auto-advance trigger keeps the auto channel.
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(
        events.iter().any(
            |event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Tasks))
                && event.actor_channel() == Some(Actor::OverseerAgent)
        ),
        "the step-back records the deciding actor"
    );
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::ArtifactVersionAppended)
                && event.actor_channel() == Some(Actor::OverseerAgent)),
        "the summary seed goes through the hub with the deciding actor"
    );
    assert!(
        events.iter().any(
            |event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Review))
                && event.actor_channel() == Some(Actor::Auto)
        ),
        "the auto-triggered advancement carries the auto channel"
    );

    // The decision is consumed: a retry on the stepped-back ticket is refused
    // (it no longer stands at Review) — no duplicated todos, versions, or events.
    let counts_before = (
        EventLogService::new().count().await.unwrap(),
        tasks_artifact.versions.len(),
    );
    assert!(
        engine
            .record_review_outcome(
                &ticket_ref,
                StageOutcome::Rework {
                    summary: "close the review gaps".to_string(),
                    findings: vec![finding_one.clone()],
                },
                Actor::OverseerAgent,
            )
            .await
            .is_err()
    );
    let tasks_artifact_after = ArtifactRepository
        .find_by_ticket_and_stage(&ticket_ref, Stage::Tasks)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tasks_artifact_after.versions.len(), counts_before.1);
    assert_eq!(EventLogService::new().count().await.unwrap(), counts_before.0);
}

#[laravel::test]
async fn test_failures_step_the_ticket_back_to_tasks_with_failed_test_lineage(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = advanced_to_test(&engine).await;

    // Failed-test findings: record-only todos on the ticket's Test artifact.
    let failed_ui = add_record_only_todo(&ticket_ref, Stage::Test).await;
    let failed_integration = add_record_only_todo(&ticket_ref, Stage::Test).await;

    // Empty findings are refused while the ticket still stands at Test: a
    // stepped-back ticket must carry new todos (422 + refusal event).
    assert!(
        engine
            .record_test_outcome(
                &ticket_ref,
                StageOutcome::Rework {
                    summary: "nothing to fix".to_string(),
                    findings: vec![],
                },
                Actor::HumanUi,
            )
            .await
            .is_err(),
        "rework without findings is refused"
    );
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageActionRefused)),
        "the empty-findings refusal is audited"
    );

    let rework = engine
        .record_test_outcome(
            &ticket_ref,
            StageOutcome::Rework {
                summary: "fix the failed tests".to_string(),
                findings: vec![failed_ui.clone(), failed_integration.clone()],
            },
            Actor::HumanUi,
        )
        .await
        .unwrap();
    assert_eq!(rework.reference(), ticket_ref);
    assert_eq!(rework.stage, Stage::Tasks);
    assert_eq!(rework.status, TicketStatus::InProgress);

    let tasks_artifact = ArtifactRepository
        .find_by_ticket_and_stage(&ticket_ref, Stage::Tasks)
        .await
        .unwrap()
        .unwrap();
    let new_todos: Vec<_> = TodoRepository
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|todo| todo.artifact_id == tasks_artifact.db_id && todo.lineage_todo_id.is_some())
        .collect();
    assert_eq!(new_todos.len(), 2);
    let mut lineage: Vec<Option<String>> = new_todos.iter().map(|todo| todo.lineage_todo_id.clone()).collect();
    lineage.sort();
    let mut findings: Vec<String> = vec![failed_ui.as_str().to_string(), failed_integration.as_str().to_string()];
    findings.sort();
    assert_eq!(
        lineage,
        findings.into_iter().map(Some).collect::<Vec<_>>(),
        "rework todos carry lineage to the failed-test findings"
    );

    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(events.iter().any(
        |event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Tasks))
            && event.actor_channel() == Some(Actor::HumanUi)
    ));
}

#[laravel::test]
async fn review_pass_advances_the_ticket_to_test(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = seeded_ticket(&engine).await;
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    add_todos(&ticket_ref, Stage::Tasks, 1).await;
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();

    let test = engine
        .record_review_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(test.reference(), ticket_ref);
    assert_eq!(test.stage, Stage::Test);
    assert_eq!(test.status, TicketStatus::Pending);
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);

    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Test)))
    );
}

#[laravel::test]
async fn rework_cycles_recur_on_the_one_ticket(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = seeded_ticket(&engine).await;

    // Tasks → (auto) Review → gaps → step back to Tasks → (auto) Review →
    // pass → Test → fails → step back to Tasks. Stage positions recur on the
    // one ticket; progression is never assumed linear.
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    add_todos(&ticket_ref, Stage::Tasks, 2).await;
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();

    let gap = add_record_only_todo(&ticket_ref, Stage::Review).await;
    engine
        .record_review_outcome(
            &ticket_ref,
            StageOutcome::Rework {
                summary: "close the gaps".to_string(),
                findings: vec![gap],
            },
            Actor::KanByteAgent,
        )
        .await
        .unwrap();

    // The stepped-back ticket's todos execute → auto-advance fires again.
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    engine
        .on_tasks_execution_complete(&ticket_ref, Actor::Auto)
        .await
        .unwrap();

    engine
        .record_review_outcome(&ticket_ref, StageOutcome::Advance, Actor::KanByteAgent)
        .await
        .unwrap();

    let failed = add_record_only_todo(&ticket_ref, Stage::Test).await;
    let rework_two = engine
        .record_test_outcome(
            &ticket_ref,
            StageOutcome::Rework {
                summary: "fix the failures".to_string(),
                findings: vec![failed],
            },
            Actor::KanByteAgent,
        )
        .await
        .unwrap();
    assert_eq!(rework_two.stage, Stage::Tasks);

    // ONE ticket for the whole cycle; the recurrence shows in the trigger
    // history: Tasks triggered four times (create-tasks, Go, two step-backs),
    // Review auto-triggered twice, Test once.
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Tasks)), 4);
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Review)), 2);
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Test)), 1);
}

// ---------------------------------------------------------------------------
// Auto-advance (pipeline-orchestration R4/R5)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn tasks_completion_auto_advances_to_review_with_the_auto_actor(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = seeded_ticket(&engine).await;
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    add_todos(&ticket_ref, Stage::Tasks, 2).await;

    // Precondition not met → refusal recorded with the reporting channel.
    assert!(
        engine
            .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
            .await
            .is_err()
    );
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    let refused = events
        .iter()
        .find(|event| event.event_kind() == Some(EventKind::StageActionRefused))
        .unwrap();
    assert_eq!(refused.actor_channel(), Some(Actor::KanByteAgent));
    let reloaded = TicketRepository.find_by_reference(&ticket_ref).await.unwrap().unwrap();
    assert_eq!(
        reloaded.stage,
        Stage::Tasks,
        "the ticket stays at Tasks while the todo list is incomplete"
    );

    // All actionable todos complete → the Review action auto-triggers IN PLACE.
    complete_all_actionable(&ticket_ref, Stage::Tasks).await;
    let review = engine
        .on_tasks_execution_complete(&ticket_ref, Actor::KanByteAgent)
        .await
        .unwrap();
    assert_eq!(review.reference(), ticket_ref);
    assert_eq!(review.stage, Stage::Review);
    let tasks_reloaded = TicketRepository.find_by_reference(&ticket_ref).await.unwrap().unwrap();
    assert_eq!(
        tasks_reloaded.status,
        TicketStatus::Pending,
        "the advancement lands Pending (Go marks execution InProgress)"
    );

    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    let triggered = events
        .iter()
        .find(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Review)))
        .unwrap();
    assert_eq!(
        triggered.actor_channel(),
        Some(Actor::Auto),
        "the auto-trigger is logged with actor `auto`"
    );

    // Auto-advance stops here: Review completion is an outcome decision
    // (record_review_outcome), not engine-observable state — the ticket stands
    // at Review and nothing else fires on its own.
    assert_eq!(
        TicketRepository
            .find_by_reference(&ticket_ref)
            .await
            .unwrap()
            .unwrap()
            .stage,
        Stage::Review,
        "auto-advance stops until the Review outcome is recorded"
    );
}

#[laravel::test]
async fn go_marks_the_ticket_in_progress_and_is_idempotent(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = seeded_ticket(&engine).await;

    let running = engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(
        running.status,
        TicketStatus::InProgress,
        "Go marks the ticket in-progress (R2)"
    );
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    let triggered = events
        .iter()
        .rev()
        .find(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Tasks)))
        .unwrap();
    assert_eq!(triggered.actor_channel(), Some(Actor::HumanUi));

    // Go while running: no duplicate trigger event, status unchanged.
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    // create-tasks advancement + the single Go execution trigger.
    assert_eq!(count_kind(&events, EventKind::StageTriggered(Stage::Tasks)), 2);
}

#[laravel::test]
async fn test_execution_marks_the_ticket_in_progress(_app: Application) {
    // design.md known deviation: the Flow.drawio lane-6 label ("the Review
    // ticket is marked as in progress") is a diagram typo — under the
    // single-ticket lifecycle the same ticket walks stages in place, and the
    // ticket is the one marked in-progress when Test execution is triggered.
    let engine = PipelineEngine::new();
    let ticket_ref = advanced_to_test(&engine).await;

    let started = engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(started.status, TicketStatus::InProgress);
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Test)))
    );
}

// ---------------------------------------------------------------------------
// Done terminal (ticket-lifecycle) + Restart via Brief
// ---------------------------------------------------------------------------

#[laravel::test]
async fn test_pass_advances_the_ticket_to_the_terminal_done_stage(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = advanced_to_test(&engine).await;
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();

    let done = engine
        .record_test_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(
        done.reference(),
        ticket_ref,
        "Done is the final stage of the one ticket"
    );
    assert_eq!(done.stage, Stage::Done);
    assert_eq!(done.status, TicketStatus::Done, "the ticket is terminal on arrival");
    assert!(done.is_terminal());
    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);

    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Done)))
    );
    assert_eq!(
        done.db_id,
        TicketRepository
            .find_by_reference(&ticket_ref)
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
    let ticket_ref = advanced_to_test(&engine).await;
    let done = engine
        .record_test_outcome(&ticket_ref, StageOutcome::Advance, Actor::HumanUi)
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
async fn restart_via_brief_resets_the_ticket_preserving_its_history(_app: Application) {
    let engine = PipelineEngine::new();
    let ticket_ref = seeded_ticket(&engine).await;
    engine.start_execution(&ticket_ref, Actor::HumanUi).await.unwrap();

    let restart = engine
        .restart_via_brief(
            &ticket_ref,
            "the auth flow needs SSO; keep the session store",
            Actor::OverseerAgent,
        )
        .await
        .unwrap();
    assert_eq!(
        restart.reference(),
        ticket_ref,
        "the SAME ticket resets — no new ticket"
    );
    assert_eq!(restart.stage, Stage::Brief);
    assert_eq!(
        restart.status,
        TicketStatus::Pending,
        "a restart Brief awaits its own green light"
    );

    // Everything learned is already on the ticket: the learnings land as a
    // fresh Brief artifact version (append-only — the original versions stay
    // readable), and the full event history is preserved.
    let brief_versions = app::application::artifacts::ArtifactService::new()
        .versions(&ticket_ref, Stage::Brief)
        .await
        .unwrap();
    assert_eq!(brief_versions.len(), 1);
    assert!(brief_versions[0].content().contains("the auth flow needs SSO"));

    assert_eq!(TicketRepository.all().await.unwrap().len(), 1);
    let events = EventLogService::new().events_for(&ticket_ref).await.unwrap();
    assert!(events.iter().any(|event| event.kind == "ticket_created"));
    assert!(events.iter().any(|event| event.kind == "human_green_light"));
    assert!(events.iter().any(|event| event.kind == "stage_triggered"));
    assert!(
        events.iter().any(
            |event| event.event_kind() == Some(EventKind::StageTriggered(Stage::Brief))
                && event.actor_channel() == Some(Actor::OverseerAgent)
        ),
        "the restart trigger records the deciding actor"
    );

    // The reset ticket is usable again: green light + create spec work.
    engine.green_light(&ticket_ref, Actor::HumanUi).await.unwrap();
    let spec = engine.create_spec(&ticket_ref, Actor::HumanUi).await.unwrap();
    assert_eq!(spec.stage, Stage::Spec);
    assert_eq!(spec.reference(), ticket_ref);
}
