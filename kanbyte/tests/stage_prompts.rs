//! add-stage-prompt-files resolver tests (task 5.1): the project-file-over-
//! stock resolution rules — a present non-blank project file wins (source
//! `project`); blank / missing / unset all fall through to the embedded stock
//! (source `default`); and the read is UNCACHED (an edit is seen on the next
//! resolve — no restart, no flush).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::Application;

use app::application::settings::SettingsService;
use app::application::stage_prompts::{PromptSource, project_prompt_path, resolve, stock_prompt};
use app::domain::{Actor, SettingKey, Stage};

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// A unique scratch project directory, created empty.
fn scratch_project_dir() -> PathBuf {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("kanbyte-test-resolver-{}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Point the app's `project_dir` setting at a fresh scratch project directory.
async fn set_project_dir(dir: &Path) {
    SettingsService::new()
        .set(SettingKey::ProjectDir, dir.to_string_lossy().as_ref(), Actor::Auto)
        .await
        .unwrap();
}

/// Write a stage's project prompt file (creating the directory as needed).
fn write_prompt_file(dir: &Path, stage: Stage, content: &str) {
    let path = project_prompt_path(dir.to_string_lossy().as_ref(), stage);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

#[laravel::test]
async fn the_project_file_wins_over_the_stock(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    write_prompt_file(&dir, Stage::Spec, "the project's spec prompt");

    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.content, "the project's spec prompt");
    assert_eq!(resolved.source, PromptSource::Project);
}

#[laravel::test]
async fn a_blank_project_file_is_unset_and_resolves_stock(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    write_prompt_file(&dir, Stage::Spec, "   \n\t\n");

    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.content, stock_prompt(Stage::Spec));
    assert_eq!(resolved.source, PromptSource::Default);
}

#[laravel::test]
async fn a_missing_directory_resolves_stock(_app: Application) {
    // project_dir set, but the kanbyte/prompts directory was never created —
    // "no customization yet": every stage resolves stock (zero setup).
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    let resolved = resolve(Stage::Brief).await.unwrap();
    assert_eq!(resolved.content, stock_prompt(Stage::Brief));
    assert_eq!(resolved.source, PromptSource::Default);
}

#[laravel::test]
async fn an_unset_project_dir_resolves_stock(_app: Application) {
    // The dev-instance shape: no docroot configured at all.
    let resolved = resolve(Stage::Done).await.unwrap();
    assert_eq!(resolved.content, stock_prompt(Stage::Done));
    assert_eq!(resolved.source, PromptSource::Default);
}

#[laravel::test]
async fn the_read_is_uncached_an_edit_reaches_the_next_resolve(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    // No file yet: stock.
    let resolved = resolve(Stage::Review).await.unwrap();
    assert_eq!(resolved.source, PromptSource::Default);

    // A hand edit (or a git pull) reaches the NEXT resolve — no restart, no
    // flush-cache (the prompts are content, read per use).
    write_prompt_file(&dir, Stage::Review, "the edited review prompt");
    let resolved = resolve(Stage::Review).await.unwrap();
    assert_eq!(resolved.content, "the edited review prompt");
    assert_eq!(resolved.source, PromptSource::Project);

    // And the next edit again — the read never caches.
    write_prompt_file(&dir, Stage::Review, "the second edit");
    let resolved = resolve(Stage::Review).await.unwrap();
    assert_eq!(resolved.content, "the second edit");
}
