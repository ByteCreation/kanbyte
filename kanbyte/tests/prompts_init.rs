//! add-stage-prompt-files gate — `kanbyte:prompts-init` (task 5.5): the
//! stock files materialize into the project's prompt directory (target: the
//! `project_dir` setting or an explicit path argument), idempotent on re-run
//! (existing files skipped), `--force` overwrites (the console restore-to-
//! default door). Replaces the retired `kanbyte:seed-prompts`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::settings::SettingsService;
use app::application::stage_prompts::{project_prompt_path, stock_prompt};
use app::domain::{Actor, SettingKey, Stage};

const FLOW_ORDER: [Stage; 6] = [
    Stage::Brief,
    Stage::Spec,
    Stage::Tasks,
    Stage::Review,
    Stage::Test,
    Stage::Done,
];

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// A unique scratch project directory, created empty.
fn scratch_project_dir() -> PathBuf {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("kanbyte-test-prompts-init-{}-{seq}", std::process::id()));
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

#[laravel::test]
async fn prompts_init_materializes_the_six_stock_files(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    app.command("kanbyte:prompts-init")
        .await
        .assert_successful()
        .assert_output_contains("stage prompts:");

    for stage in FLOW_ORDER {
        let path = project_prompt_path(dir.to_string_lossy().as_ref(), stage);
        assert!(path.exists(), "{} exists", path.display());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), stock_prompt(stage));
    }
}

#[laravel::test]
async fn prompts_init_is_idempotent_and_skips_existing_files(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    app.command("kanbyte:prompts-init").await.assert_successful();
    // A customization in place: the re-run must not clobber it.
    std::fs::write(
        project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec),
        "the project's customization",
    )
    .unwrap();

    app.command("kanbyte:prompts-init")
        .await
        .assert_successful()
        .assert_output_contains("0 written, 6 skipped");
    assert_eq!(
        std::fs::read_to_string(project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec)).unwrap(),
        "the project's customization"
    );
}

#[laravel::test]
async fn prompts_init_force_overwrites_with_the_stock(app: Application) {
    let dir = scratch_project_dir();
    set_project_dir(&dir).await;

    app.command("kanbyte:prompts-init").await.assert_successful();
    std::fs::write(
        project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec),
        "a customization to revert",
    )
    .unwrap();

    app.command("kanbyte:prompts-init --force")
        .await
        .assert_successful()
        .assert_output_contains("6 written, 0 skipped");
    assert_eq!(
        std::fs::read_to_string(project_prompt_path(dir.to_string_lossy().as_ref(), Stage::Spec)).unwrap(),
        stock_prompt(Stage::Spec)
    );
}

#[laravel::test]
async fn prompts_init_takes_an_explicit_path_argument(app: Application) {
    // No project_dir set — the argument is the target.
    let dir = scratch_project_dir();

    app.command(&format!("kanbyte:prompts-init {}", dir.to_string_lossy()))
        .await
        .assert_successful();
    for stage in FLOW_ORDER {
        assert!(project_prompt_path(dir.to_string_lossy().as_ref(), stage).exists());
    }
}

#[laravel::test]
async fn prompts_init_without_a_target_fails_with_guidance(app: Application) {
    // No project_dir setting, no argument: exit 1 + the guidance on stderr.
    app.command("kanbyte:prompts-init")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("no project directory");
}
