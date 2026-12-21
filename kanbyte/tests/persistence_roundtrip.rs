//! Phase C gate C3 — round-trip tests for the persistence layer.
//!
//! Every repository write is read back through the domain traits: minted ids,
//! append-only artifact versions, dependency gating, agent-run lifecycle
//! (heartbeat / sign-off / error / thinking fallback / herdr tab), the full
//! 20-kind event log (R1 categories plus the ticket-lifecycle R4 soft-delete /
//! restore kinds), chain traversal with rework cycles, and the schema-only
//! stage_prompts / agent_tokens tables (G7 additions; N2 — fake tokens only).

use laravel::Application;
use laravel::model::create;

use app::domain::agent::StandardRoster;
use app::domain::{
    Actor, AgentRun as AgentRunTrait, Artifact as ArtifactTrait, ArtifactVersion, Dependency, DependencyStatuses,
    DependencyTarget, EdgeKind, EventKind, HerdrTabId, Roster, RunStatus, Stage, SubAgentRole, ThinkingFallback,
    ThinkingLevel, Ticket as TicketTrait, TicketChain as TicketChainTrait, TicketStatus, Todo as TodoTrait, TodoStatus,
    owning_session_name,
};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::chain::ChainRepository;
use app::infra::sqlite::dependencies::DependencyRepository;
use app::infra::sqlite::events::EventRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;
use app::models::{AgentToken, StagePrompt, TicketStage};

#[laravel::test]
async fn ticket_create_mints_references_and_round_trips_fields(_app: Application) {
    let tickets = TicketRepository;
    let first = tickets
        .create(NewTicket {
            title: "auth refactor".to_string(),
            description: "refactor the auth layer".to_string(),
            stage: Stage::Brief,
            tags: vec!["auth".to_string(), "ui".to_string()],
        })
        .await
        .unwrap();
    assert_eq!(first.reference(), "KB-1");
    assert_eq!(first.status(), TicketStatus::Pending);
    assert!(!first.is_terminal());

    let second = tickets
        .create(NewTicket {
            title: "spec the auth layer".to_string(),
            description: String::new(),
            stage: Stage::Spec,
            tags: vec![],
        })
        .await
        .unwrap();
    assert_eq!(second.reference(), "KB-2");

    // JSON tags and text fields survive the round trip.
    let reloaded = tickets.find_by_reference("KB-1").await.unwrap().unwrap();
    assert_eq!(reloaded.title, "auth refactor");
    assert_eq!(reloaded.description, "refactor the auth layer");
    assert_eq!(reloaded.tags(), vec!["auth".to_string(), "ui".to_string()]);
    assert_eq!(reloaded.stage(), Stage::Brief);
}

#[laravel::test]
async fn chain_traversal_round_trips_with_rework_cycles(_app: Application) {
    let chains = ChainRepository;
    // Happy path KB-1 → KB-2 → KB-3, then review gaps spawn rework KB-7
    // closing KB-3 (pipeline-orchestration R3).
    chains.link(EdgeKind::Generated, "KB-1", "KB-2").await.unwrap();
    chains.link(EdgeKind::ClosedBy, "KB-2", "KB-1").await.unwrap();
    chains.link(EdgeKind::Generated, "KB-2", "KB-3").await.unwrap();
    chains.link(EdgeKind::ClosedBy, "KB-3", "KB-2").await.unwrap();
    chains.link(EdgeKind::Generated, "KB-3", "KB-7").await.unwrap();
    chains.link(EdgeKind::ClosedBy, "KB-7", "KB-3").await.unwrap();
    chains.link(EdgeKind::Origin, "KB-3", "KB-1").await.unwrap();
    chains.link(EdgeKind::Origin, "KB-7", "KB-1").await.unwrap();

    let graph = chains.graph().await.unwrap();
    assert_eq!(graph.traverse("KB-1"), ["KB-1", "KB-2", "KB-3", "KB-7"]);
    assert_eq!(graph.origin("KB-7"), Some("KB-1".to_string()));
    assert_eq!(graph.closed_by("KB-3"), Some("KB-7".to_string()));
    assert_eq!(graph.predecessors("KB-7"), ["KB-3"]);

    // A rework cycle joins back but never hangs traversal.
    chains.link(EdgeKind::Generated, "TASKS", "REVIEW").await.unwrap();
    chains.link(EdgeKind::Generated, "REVIEW", "TASKS").await.unwrap();
    let graph = chains.graph().await.unwrap();
    assert_eq!(graph.traverse("TASKS"), ["TASKS", "REVIEW"]);

    // edges_for surfaces every edge touching KB-3 at either endpoint.
    let edges = chains.edges_for("KB-3").await.unwrap();
    assert_eq!(edges.len(), 5);
}

#[laravel::test]
async fn artifact_versions_append_monotonically_and_never_overwrite(_app: Application) {
    let artifacts = ArtifactRepository;
    let artifact = artifacts.create("KB-2", Stage::Spec).await.unwrap();
    assert!(artifact.versions().is_empty());
    assert_eq!(artifact.current_version(), None);

    let with_first = artifacts.append_version(artifact.db_id, "draft spec").await.unwrap();
    assert_eq!(with_first.versions().len(), 1);
    let with_second = artifacts
        .append_version(with_first.db_id, "regenerated spec")
        .await
        .unwrap();
    assert_eq!(with_second.versions().len(), 2);
    assert_eq!(with_second.current_version().unwrap().version(), 2);

    // Reload from the DB: append-only, monotonic without gaps, content kept.
    let reloaded = artifacts.find_by_ticket("KB-2").await.unwrap().unwrap();
    let numbers: Vec<u32> = reloaded.versions().iter().map(ArtifactVersion::version).collect();
    assert_eq!(numbers, [1, 2]);
    assert_eq!(reloaded.versions()[0].content(), "draft spec");
    assert_eq!(reloaded.versions()[1].content(), "regenerated spec");

    // The in-memory trait mutator satisfies the same contract without writing.
    let fresh = artifacts.create("KB-3", Stage::Brief).await.unwrap();
    let mut view = fresh.clone();
    assert_eq!(view.append_version("one").version(), 1);
    assert_eq!(view.append_version("two").version(), 2);
    assert_eq!(view.versions().len(), 2);
    let persisted = artifacts.find(fresh.db_id).await.unwrap().unwrap();
    assert!(persisted.versions().is_empty(), "view appends must not touch the DB");
}

#[laravel::test]
async fn todo_status_and_assignment_round_trip(_app: Application) {
    let artifacts = ArtifactRepository;
    let todos = TodoRepository;
    let artifact = artifacts.create("KB-1", Stage::Tasks).await.unwrap();

    let todo = todos.create(artifact.db_id).await.unwrap();
    assert_eq!(todo.status(), TodoStatus::Future);
    assert!(todo.is_actionable());
    assert!(!todo.is_record_only());
    assert_eq!(todo.assigned_agent(), None);

    let in_progress = todos
        .set_status(todo.id().as_str(), TodoStatus::InProgress)
        .await
        .unwrap();
    assert_eq!(in_progress.status(), TodoStatus::InProgress);
    let assigned = todos
        .assign_agent(todo.id().as_str(), "TASK-EXECUTOR ada")
        .await
        .unwrap();
    assert_eq!(assigned.assigned_agent(), Some("TASK-EXECUTOR ada"));
    let complete = todos
        .set_status(assigned.id().as_str(), TodoStatus::Complete)
        .await
        .unwrap();
    assert_eq!(complete.status(), TodoStatus::Complete);

    // The id is stable across every status change (design decision 6).
    assert_eq!(complete.id(), todo.id());

    // Record-only semantics live on the trait (artifacts-and-todos R3).
    let mut record = complete.clone();
    record.set_status(TodoStatus::RecordOnly);
    assert!(record.is_record_only());
    assert!(!record.is_actionable());
}

#[laravel::test]
async fn dependencies_gate_on_prerequisites_and_round_trip(_app: Application) {
    let artifacts = ArtifactRepository;
    let todos = TodoRepository;
    let deps = DependencyRepository;
    let artifact = artifacts.create("KB-1", Stage::Tasks).await.unwrap();
    let t1 = todos.create(artifact.db_id).await.unwrap();
    let t2 = todos.create(artifact.db_id).await.unwrap();

    deps.link(t1.id(), DependencyTarget::Todo(t2.id().clone()))
        .await
        .unwrap();
    deps.link(t1.id(), DependencyTarget::Ticket("KB-2".to_string()))
        .await
        .unwrap();

    let graph = deps.graph().await.unwrap();
    assert_eq!(
        graph.prerequisites(t1.id()),
        [
            DependencyTarget::Todo(t2.id().clone()),
            DependencyTarget::Ticket("KB-2".to_string()),
        ]
    );
    assert_eq!(graph.dependents(t2.id()), [t1.id().clone()]);

    // Fail-closed gating on unknown statuses (domain contract).
    let empty = DependencyStatuses::default();
    assert!(graph.is_blocked(t1.id(), &empty));

    let mut statuses = DependencyStatuses::default();
    statuses.todos.insert(t2.id().clone(), TodoStatus::Complete);
    statuses.tickets.insert("KB-2".to_string(), TicketStatus::Closed);
    assert!(!graph.is_blocked(t1.id(), &statuses));

    // Re-linking is idempotent; DB-side queries mirror the graph.
    deps.link(t1.id(), DependencyTarget::Todo(t2.id().clone()))
        .await
        .unwrap();
    assert_eq!(deps.graph().await.unwrap().links.len(), 2);
    assert_eq!(deps.prerequisites(t1.id()).await.unwrap().len(), 2);
    assert_eq!(deps.dependents(t2.id()).await.unwrap(), [t1.id().clone()]);
}

#[laravel::test]
async fn agent_run_lifecycle_round_trips(_app: Application) {
    let runs = AgentRunRepository;
    let owner = runs
        .create(NewAgentRun {
            ticket_reference: "KB-7".to_string(),
            role: None,
            session_name: owning_session_name("KB-7", "auth refactor"),
            opencode_session_id: Some("ses_owner_7".to_string()),
        })
        .await
        .unwrap();
    assert_eq!(owner.role(), None);
    assert_eq!(owner.session_name(), "KB-7 auth refactor");
    assert_eq!(
        owner.opencode_session_id.as_deref(),
        Some("ses_owner_7"),
        "the OpenCode session id round-trips (D-part-3b migration 120012)"
    );
    assert_eq!(owner.status(), RunStatus::Active);
    assert_eq!(owner.heartbeat_count(), 0);
    assert_eq!(owner.signoff_iterations(), 0);

    let executor = runs
        .create(NewAgentRun {
            ticket_reference: "KB-7".to_string(),
            role: Some(SubAgentRole::TaskExecutor),
            session_name: StandardRoster::session_name("KB-7", SubAgentRole::TaskExecutor, "ada"),
            opencode_session_id: None,
        })
        .await
        .unwrap();
    assert_eq!(executor.role(), Some(SubAgentRole::TaskExecutor));
    assert_eq!(executor.session_name(), "KB-7 TASK-EXECUTOR ada");
    assert_eq!(executor.opencode_session_id, None);

    // Owning-agent pairing is discoverable through the ticket reference.
    let ticket_runs = runs.for_ticket("KB-7").await.unwrap();
    assert_eq!(ticket_runs.len(), 2);
    assert_eq!(ticket_runs[0].db_id, owner.db_id);

    // Heartbeats: counter plus wall-clock liveness for the Phase D5 sweep.
    let beated = runs.record_heartbeat(owner.db_id).await.unwrap();
    let beated = runs.record_heartbeat(beated.db_id).await.unwrap();
    assert_eq!(beated.heartbeat_count(), 2);
    assert!(beated.last_heartbeat_at.is_some());

    // Status transitions and error recording.
    let paused = runs.set_status(owner.db_id, RunStatus::Paused).await.unwrap();
    assert_eq!(paused.status(), RunStatus::Paused);
    let failed = runs.record_error(owner.db_id, "heartbeat timeout").await.unwrap();
    assert_eq!(failed.error(), Some("heartbeat timeout"));
    let completed = runs.set_status(failed.db_id, RunStatus::Completed).await.unwrap();
    assert_eq!(completed.status(), RunStatus::Completed);

    // Reviewer sign-off iterations count until sign-off (agent-integration R2).
    let mut iterations = executor.db_id;
    for _ in 0..3 {
        iterations = runs.record_signoff_iteration(iterations).await.unwrap().db_id;
    }
    assert_eq!(runs.find(iterations).await.unwrap().unwrap().signoff_iterations(), 3);

    // Thinking fallback: requested High, actually run at Default.
    let with_fallback = runs
        .record_thinking_fallback(
            executor.db_id,
            ThinkingFallback {
                requested: ThinkingLevel::High,
                actual: ThinkingLevel::Default,
            },
        )
        .await
        .unwrap();
    assert_eq!(with_fallback.thinking(), ThinkingLevel::Default);
    assert_eq!(
        with_fallback.thinking_fallback(),
        Some(ThinkingFallback {
            requested: ThinkingLevel::High,
            actual: ThinkingLevel::Default,
        })
    );

    // Herdr tab lifecycle: attach, then clear on stage advance.
    let tab = HerdrTabId::new(42);
    let attached = runs.attach_herdr_tab(executor.db_id, tab).await.unwrap();
    assert_eq!(attached.herdr_tab(), Some(tab));
    let cleared = runs.clear_herdr_tab(attached.db_id).await.unwrap();
    assert_eq!(cleared.herdr_tab(), None);
}

#[laravel::test]
async fn event_log_records_every_kind_in_append_order(_app: Application) {
    let events = EventRepository;
    let kinds = [
        EventKind::TicketCreated,
        EventKind::HumanGreenLight,
        EventKind::StageTriggered(Stage::Spec),
        EventKind::ArtifactVersionAppended,
        EventKind::StagePromptVersionAppended,
        EventKind::TodoStatusChanged,
        EventKind::Paused,
        EventKind::Resumed,
        EventKind::MessageInjected,
        EventKind::SubAgentSpawned,
        EventKind::SubAgentArchived,
        EventKind::SubAgentRenamed,
        EventKind::ReviewerSignoffIteration,
        EventKind::TicketClosed,
        EventKind::TicketSoftDeleted,
        EventKind::TicketRestored,
        EventKind::ReworkTicketCreated,
        EventKind::StallDetected,
        EventKind::StallRecoveryAttempted,
        EventKind::ThinkingFallbackRecorded,
        EventKind::StageActionRefused,
        EventKind::AgentSpawnFailed,
        EventKind::OwningSessionArchived,
    ];
    assert_eq!(
        kinds.len(),
        23,
        "history-and-event-log R1 (18 recorded kinds) plus the ticket-lifecycle R4 soft-delete/restore kinds, the pipeline-orchestration R2 refusal kind (FLAG D2), the live-spawn fail-soft audit kind (add-live-agent-spawn L7), and the chain-close owning-session archival kind (add-agent-lifecycle-archive D5)"
    );

    for kind in kinds {
        events.record("KB-1", kind, Actor::Auto, "detail").await.unwrap();
    }

    let all = events.all_events().await.unwrap();
    assert_eq!(all.len(), 23);
    assert_eq!(events.count().await.unwrap(), 23);

    // seq is the global append order: strictly increasing from 1.
    for (index, stored) in all.iter().enumerate() {
        assert_eq!(stored.seq, index as i64 + 1);
    }

    // Every stored kind parses back to the domain variant, including the
    // stage carried by StageTriggered.
    for (kind, stored) in kinds.iter().zip(&all) {
        assert_eq!(stored.event_kind(), Some(*kind));
        assert_eq!(stored.actor_channel(), Some(Actor::Auto));
        assert_eq!(stored.ticket_reference, "KB-1");
    }
    let stage_event = all.iter().find(|stored| stored.kind == "stage_triggered").unwrap();
    assert_eq!(stage_event.stage.as_deref(), Some("spec"));

    // events_for is the History dropdown timeline: append order, filtered.
    events
        .record("KB-2", EventKind::TicketCreated, Actor::HumanUi, "other ticket")
        .await
        .unwrap();
    let for_kb_1 = events.events_for("KB-1").await.unwrap();
    assert_eq!(for_kb_1.len(), 23);
    assert!(for_kb_1.windows(2).all(|pair| pair[0].seq < pair[1].seq));
}

#[laravel::test]
async fn stage_prompt_versions_are_unique_per_stage(_app: Application) {
    // G7-flagged table (task 4.6): schema + constraint, no service path yet.
    let first = create!(StagePrompt {
        stage: TicketStage::Brief,
        version: 1,
        content: "v1".to_string(),
    })
    .await
    .unwrap();
    assert_eq!(first.version, 1);

    let collision = create!(StagePrompt {
        stage: TicketStage::Brief,
        version: 1,
        content: "v1 again".to_string(),
    })
    .await;
    assert!(collision.is_err(), "duplicate (stage, version) must fail");

    assert!(
        create!(StagePrompt {
            stage: TicketStage::Brief,
            version: 2,
            content: "v2".to_string(),
        })
        .await
        .is_ok()
    );

    // The same version number is fine for a different stage.
    assert!(
        create!(StagePrompt {
            stage: TicketStage::Spec,
            version: 1,
            content: "spec v1".to_string(),
        })
        .await
        .is_ok()
    );
}

#[laravel::test]
async fn agent_tokens_are_unique_and_scoped(_app: Application) {
    // N2: schema only — fake placeholder values, never real credentials.
    let token = create!(AgentToken {
        name: "ci-agent".to_string(),
        token: "fake-test-token-not-a-credential".to_string(),
        scopes: vec!["tickets:read".to_string()],
    })
    .await
    .unwrap();
    assert_eq!(token.scopes.0, vec!["tickets:read".to_string()]);
    assert!(token.revoked_at.is_none());

    let collision = create!(AgentToken {
        name: "other-agent".to_string(),
        token: "fake-test-token-not-a-credential".to_string(),
        scopes: vec![],
    })
    .await;
    assert!(collision.is_err(), "duplicate token must fail");
}
