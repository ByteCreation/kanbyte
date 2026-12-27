//! `kanbyte:prompts-init` (add-stage-prompt-files task 2.1) — materialize
//! the stock stage prompt files into the project's prompt directory
//! (`<project_dir>/kanbyte/prompts/`), giving the project its editable,
//! committable copies (the resolution doors then read the PROJECT files).
//!
//! Target: the `project_dir` setting, or an explicit path argument.
//! Idempotent: existing files are skipped (a re-run never clobbers
//! customization); `--force` overwrites them with the stock content — the
//! console restore-to-default door (the Settings pane and
//! `POST /api/prompts/{stage}/restore-default` perform the same copy).
//! Replaces the retired `kanbyte:seed-prompts` (the DB-seeded store is gone —
//! prompts live in files, not the database).

use laravel::console::{Console, command};

use crate::application::settings::SettingsService;
use crate::application::stage_prompts::{project_prompt_path, project_prompts_dir, stock_prompt};
use crate::domain::Stage;

/// The six stages in flow order.
const FLOW_ORDER: [Stage; 6] = [
    Stage::Brief,
    Stage::Spec,
    Stage::Tasks,
    Stage::Review,
    Stage::Test,
    Stage::Done,
];

#[command("kanbyte:prompts-init")]
async fn prompts_init(
    /// The project directory to materialize into (default: the project_dir setting)
    path: Option<String>,
    /// Overwrite existing prompt files with the stock content (restore to default)
    #[arg(short, long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let project_dir = match path {
        Some(path) => path,
        None => match SettingsService::new().project_dir().await {
            Ok(Some(project_dir)) => project_dir,
            Ok(None) => {
                console.error("no project directory: pass a path argument or set the project_dir setting");
                return Ok(1);
            }
            Err(error) => {
                console.error(format!("could not read the project_dir setting: {error}"));
                return Ok(1);
            }
        },
    };

    let dir = project_prompts_dir(&project_dir);
    if let Err(error) = std::fs::create_dir_all(&dir) {
        console.error(format!("could not create {}: {error}", dir.display()));
        return Ok(1);
    }

    let mut written = 0;
    let mut skipped = 0;
    for stage in FLOW_ORDER {
        let file = project_prompt_path(&project_dir, stage);
        if file.exists() && !force {
            skipped += 1;
            continue;
        }
        if let Err(error) = std::fs::write(&file, stock_prompt(stage)) {
            console.error(format!("could not write {}: {error}", file.display()));
            return Ok(1);
        }
        written += 1;
    }

    console.line(format!(
        "stage prompts: {written} written, {skipped} skipped (existing) in {}{}",
        dir.display(),
        if force { " [--force]" } else { "" }
    ));
    Ok(0)
}
