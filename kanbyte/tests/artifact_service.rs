//! Phase D gate — D3 artifact versioning service (task 4.3) tests.
//!
//! Append-only versions (artifacts-and-todos R1): regeneration appends a new
//! version and never overwrites, repeated appends never duplicate a version or
//! the artifact row (idempotency gate), and every append emits exactly one
//! `ArtifactVersionAppended` event through the hub (task 4.1).

use laravel::Application;

use app::application::artifacts::ArtifactService;
use app::domain::{Actor, Artifact as ArtifactTrait, EventKind, Stage};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::events::EventRepository;
use app::models::Artifact as ArtifactModel;

#[laravel::test]
async fn first_append_creates_the_artifact_and_emits_exactly_one_event(_app: Application) {
    let artifacts = ArtifactService::new();

    let view = artifacts
        .append_version("KB-1", Stage::Spec, "draft spec", Actor::KanByteAgent)
        .await
        .unwrap();

    assert_eq!(view.ticket_reference(), "KB-1");
    assert_eq!(view.stage(), Stage::Spec);
    assert_eq!(view.versions().len(), 1);
    assert_eq!(view.versions()[0].version(), 1);
    assert_eq!(view.versions()[0].content(), "draft spec");

    // Exactly one event per append, through the hub.
    let recorded = EventRepository.events_for("KB-1").await.unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].event_kind(), Some(EventKind::ArtifactVersionAppended));
    assert_eq!(recorded[0].detail, "Spec v1 appended");
    assert_eq!(recorded[0].actor_channel(), Some(Actor::KanByteAgent));
}

#[laravel::test]
async fn regeneration_appends_and_never_duplicates_a_version(_app: Application) {
    let artifacts = ArtifactService::new();

    artifacts
        .append_version("KB-2", Stage::Tasks, "first task list", Actor::KanByteAgent)
        .await
        .unwrap();
    artifacts
        .append_version("KB-2", Stage::Tasks, "regenerated task list", Actor::Auto)
        .await
        .unwrap();
    artifacts
        .append_version("KB-2", Stage::Tasks, "regenerated again", Actor::HumanUi)
        .await
        .unwrap();

    // Versions are strictly increasing without gaps and never duplicated.
    let reloaded = ArtifactRepository
        .find_by_ticket_and_stage("KB-2", Stage::Tasks)
        .await
        .unwrap()
        .unwrap();
    let numbers: Vec<u32> = reloaded.versions().iter().map(|version| version.version()).collect();
    assert_eq!(numbers, [1, 2, 3]);
    let mut deduped = numbers.clone();
    deduped.dedup();
    assert_eq!(deduped.len(), 3, "no duplicate version numbers");

    // Prior versions remain readable with their original content (R1).
    assert_eq!(reloaded.versions()[0].content(), "first task list");
    assert_eq!(reloaded.versions()[1].content(), "regenerated task list");
    assert_eq!(reloaded.versions()[2].content(), "regenerated again");
}

#[laravel::test]
async fn repeated_appends_never_duplicate_the_artifact_row(_app: Application) {
    let artifacts = ArtifactService::new();

    let first = artifacts
        .append_version("KB-3", Stage::Review, "review v1", Actor::Auto)
        .await
        .unwrap();
    let second = artifacts
        .append_version("KB-3", Stage::Review, "review v2", Actor::Auto)
        .await
        .unwrap();

    // One artifact per ticket PER STAGE (unique index), same row across appends.
    assert_eq!(first.db_id, second.db_id);
    assert_eq!(ArtifactModel::query().count().await.unwrap(), 1);
    assert_eq!(second.versions().len(), 2);
}

#[laravel::test]
async fn one_ticket_owns_one_artifact_per_stage(_app: Application) {
    // Single-ticket lifecycle: as the one ticket advances, its artifacts
    // accumulate — one per stage, each independently versioned.
    let artifacts = ArtifactService::new();

    let spec = artifacts
        .append_version("KB-5", Stage::Spec, "the spec", Actor::KanByteAgent)
        .await
        .unwrap();
    let tasks = artifacts
        .append_version("KB-5", Stage::Tasks, "the task list", Actor::KanByteAgent)
        .await
        .unwrap();
    let regenerated = artifacts
        .append_version("KB-5", Stage::Spec, "the spec, regenerated", Actor::Auto)
        .await
        .unwrap();

    assert_ne!(spec.db_id, tasks.db_id, "each stage owns its own artifact row");
    assert_eq!(ArtifactModel::query().count().await.unwrap(), 2);
    assert_eq!(
        regenerated.versions().len(),
        2,
        "the Spec artifact carries both versions"
    );
    assert_eq!(tasks.versions().len(), 1);
}

#[laravel::test]
async fn versions_reader_reflects_the_append_only_log(_app: Application) {
    let artifacts = ArtifactService::new();

    assert!(
        artifacts.versions("KB-4", Stage::Test).await.unwrap().is_empty(),
        "no artifact yet"
    );
    artifacts
        .append_version("KB-4", Stage::Test, "test plan", Actor::OverseerAgent)
        .await
        .unwrap();

    let versions = artifacts.versions("KB-4", Stage::Test).await.unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].content(), "test plan");
}
