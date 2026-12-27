//! add-stage-prompt-files resolver tests (task 5.1): the project-file-over-
//! stock resolution rules — a present non-blank project file wins (source
//! `project`); blank / missing / unset all fall through to the embedded stock
//! (source `default`); and the read is UNCACHED (an edit is seen on the next
//! resolve — no restart, no flush). Plus the F1-A frontmatter contract
//! (refine-settings-prompts-and-stage-models task 2.4): the `model:` key
//! persists + resolves, resolution STRIPS the frontmatter (content is the
//! body), unset falls through, and the write round-trips content + model.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::Application;

use app::application::settings::SettingsService;
use app::application::stage_prompts::{PromptSource, project_prompt_path, resolve, stock_prompt, write_project_prompt};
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

// --- refine-settings-prompts-and-stage-models task 2.4: the F1-A
// frontmatter contract -------------------------------------------------------

#[laravel::test]
async fn a_frontmatter_model_persists_and_resolves(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    write_prompt_file(
        &dir,
        Stage::Spec,
        "---\nmodel: provider/model-id\n---\n\nthe spec prompt body",
    );

    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.model.as_deref(), Some("provider/model-id"));
    assert_eq!(resolved.content, "the spec prompt body");
    assert_eq!(resolved.source, PromptSource::Project);
}

#[laravel::test]
async fn unset_frontmatter_resolves_no_model_and_falls_through(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    // No frontmatter at all: the model is unset (the spawn follows the
    // existing pin chain).
    write_prompt_file(&dir, Stage::Spec, "a plain prompt body");
    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.model, None);
    assert_eq!(resolved.content, "a plain prompt body");

    // A BLANK `model:` key is unset too (the spec's "no frontmatter / blank"
    // rule) — the body still strips.
    write_prompt_file(&dir, Stage::Spec, "---\nmodel: \n---\n\nthe body after a blank key");
    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.model, None, "a blank model: key reads as unset");
    assert_eq!(resolved.content, "the body after a blank key");
}

#[laravel::test]
async fn resolve_strips_the_frontmatter_so_the_content_is_the_body(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    write_prompt_file(
        &dir,
        Stage::Review,
        "---\nmodel: provider/model-id\n---\n\nwork on {ticket_ref}; track /api/todos/{todo_id}",
    );

    let resolved = resolve(Stage::Review).await.unwrap();
    assert!(
        !resolved.content.contains("---") && !resolved.content.contains("model:"),
        "the frontmatter never rides the content: {}",
        resolved.content
    );
    assert_eq!(resolved.content, "work on {ticket_ref}; track /api/todos/{todo_id}");
}

#[laravel::test]
async fn the_write_round_trips_content_and_model(_app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    // A set model: the file carries the pinned frontmatter block + body.
    write_project_prompt(
        dir.to_string_lossy().as_ref(),
        Stage::Spec,
        "the written body",
        Some("provider/model-id"),
    )
    .unwrap();
    let path = project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "---\nmodel: provider/model-id\n---\n\nthe written body"
    );
    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.model.as_deref(), Some("provider/model-id"));
    assert_eq!(resolved.content, "the written body");

    // Unset: the whole-file write strips the frontmatter (the cleared state).
    write_project_prompt(dir.to_string_lossy().as_ref(), Stage::Spec, "the written body", None).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "the written body");
    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.model, None);
    assert_eq!(resolved.content, "the written body");
}

#[laravel::test]
async fn a_block_without_a_model_key_is_not_frontmatter(_app: Application) {
    // Markdown safety (the parse's judgment call): a `---` block WITHOUT a
    // `model:` key is not kanbyte frontmatter — the whole file stays content,
    // so a markdown file opening with a thematic break / heading fence is
    // never eaten.
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    write_prompt_file(&dir, Stage::Spec, "---\n# A heading fence\n---\n\nthe body");

    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.model, None);
    assert_eq!(resolved.content, "---\n# A heading fence\n---\n\nthe body");
}

#[laravel::test]
async fn a_frontmatter_only_file_resolves_project_with_a_blank_body(_app: Application) {
    // The landed blank-check convention is against the RAW file: a file that
    // carries frontmatter but a blank body is still the project's (non-blank
    // raw) — the model resolves, the content is the empty body.
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;
    write_prompt_file(&dir, Stage::Spec, "---\nmodel: provider/model-id\n---\n");

    let resolved = resolve(Stage::Spec).await.unwrap();
    assert_eq!(resolved.source, PromptSource::Project);
    assert_eq!(resolved.model.as_deref(), Some("provider/model-id"));
    assert_eq!(resolved.content, "");
}
