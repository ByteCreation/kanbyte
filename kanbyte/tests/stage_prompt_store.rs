//! Phase D gate — D6 stage prompt store (task 4.6) tests.
//!
//! DB-stored versioned stage prompts seeded from the pinned Flow.drawio
//! (agent-integration R5): seeding is idempotent, an edit appends a new version
//! that subsequent runs use while prior versions stay readable, and every
//! append emits exactly one ticketless `StagePromptVersionAppended` event
//! through the hub (task 4.1).

use laravel::Application;

use app::application::event_log::{EventLogService, NO_TICKET_REFERENCE};
use app::application::stage_prompts::{FLOW_SEED_PROMPTS, StagePromptStore};
use app::domain::{Actor, EventKind, Stage};
use app::models::StagePrompt as StagePromptModel;

fn seed_content(stage: Stage) -> &'static str {
    FLOW_SEED_PROMPTS
        .iter()
        .find(|(seeded, _)| *seeded == stage)
        .expect("every stage seeds from Flow.drawio")
        .1
}

async fn prompt_events(events: &EventLogService) -> Vec<app::infra::sqlite::events::StoredEvent> {
    events
        .all_events()
        .await
        .unwrap()
        .into_iter()
        .filter(|stored| stored.event_kind() == Some(EventKind::StagePromptVersionAppended))
        .collect()
}

#[laravel::test]
async fn seeds_every_stage_from_the_flow_diagram(_app: Application) {
    let store = StagePromptStore::new();

    assert_eq!(store.seed_if_empty().await.unwrap(), 6);

    for (stage, _) in FLOW_SEED_PROMPTS {
        let current = store.current(stage).await.unwrap().expect("stage seeded");
        assert_eq!(current.stage, stage);
        assert_eq!(current.version, 1);
        assert_eq!(current.content, seed_content(stage));
        assert!(!current.content.trim().is_empty());
    }
    assert_eq!(StagePromptModel::query().count().await.unwrap(), 6);
}

#[laravel::test]
async fn seeding_is_idempotent(_app: Application) {
    let store = StagePromptStore::new();

    assert_eq!(store.seed_if_empty().await.unwrap(), 6);
    assert_eq!(store.seed_if_empty().await.unwrap(), 0, "re-seeding changes nothing");
    assert_eq!(store.seed_if_empty().await.unwrap(), 0);
    assert_eq!(StagePromptModel::query().count().await.unwrap(), 6);

    for (stage, _) in FLOW_SEED_PROMPTS {
        assert_eq!(store.versions(stage).await.unwrap().len(), 1);
    }
}

#[laravel::test]
async fn an_edit_appends_a_version_that_subsequent_runs_use(_app: Application) {
    let store = StagePromptStore::new();
    store.seed_if_empty().await.unwrap();

    let edited = store
        .append_version(Stage::Spec, "updated spec prompt", Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(edited.version, 2);

    // Subsequent runs use the new version; the seed stays readable.
    assert_eq!(
        store.current(Stage::Spec).await.unwrap().unwrap().content,
        "updated spec prompt"
    );
    let versions = store.versions(Stage::Spec).await.unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version, 1);
    assert_eq!(versions[0].content, seed_content(Stage::Spec));

    // Other stages are untouched.
    assert_eq!(store.current(Stage::Brief).await.unwrap().unwrap().version, 1);
}

#[laravel::test]
async fn every_append_emits_exactly_one_ticketless_event(_app: Application) {
    let store = StagePromptStore::new();
    let events = EventLogService::new();

    // Seeding appends six versions → exactly six events (one per mutation).
    store.seed_if_empty().await.unwrap();
    assert_eq!(prompt_events(&events).await.len(), 6);

    store
        .append_version(Stage::Review, "sharpen the review prompt", Actor::OverseerAgent)
        .await
        .unwrap();
    let recorded = prompt_events(&events).await;
    assert_eq!(recorded.len(), 7, "one event per append, never duplicated");

    let last = recorded.last().unwrap();
    assert_eq!(last.ticket_reference, NO_TICKET_REFERENCE);
    assert_eq!(last.actor_channel(), Some(Actor::OverseerAgent));
    assert_eq!(last.detail, "Review prompt v2 appended");
}

#[laravel::test]
async fn seeding_never_disturbs_later_edits(_app: Application) {
    let store = StagePromptStore::new();
    store.seed_if_empty().await.unwrap();
    store
        .append_version(Stage::Done, "reworked done prompt", Actor::Auto)
        .await
        .unwrap();

    assert_eq!(store.seed_if_empty().await.unwrap(), 0);
    let current = store.current(Stage::Done).await.unwrap().unwrap();
    assert_eq!(current.version, 2, "seeding must not append over an edited stage");
    assert_eq!(current.content, "reworked done prompt");
}
