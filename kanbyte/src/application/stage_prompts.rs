//! Stage prompt files (add-stage-prompt-files): project-committed per-stage
//! prompts with the embedded stock files as fallback.
//!
//! The prompts an agent receives at a stage live in the PROJECT, not the
//! database: `<project_dir>/kanbyte/prompts/<stage>.md`, committed to the
//! project's git so customizations are diffable and travel with the code.
//! Resolution per stage: a present, non-blank project file wins (source
//! `project`); otherwise the embedded stock file (source `default`). A blank
//! file means unset — the same convention the settings file uses — and a
//! missing directory simply means "no customization yet", so a fresh project
//! works out of the box with zero setup.
//!
//! Resolution is UNCACHED — the file is read per use (per trigger, per
//! endpoint call), unlike kanbyte.env's read-once cache: prompts are content,
//! and "edit the file, git commits it, the next trigger uses it" must hold
//! with no restart and no flush-cache dance. The stock files are embedded via
//! `include_str!` (so every build always carries them) AND shipped in the
//! payload at `.kanbyte/app/prompts/` (the manual restore source) —
//! `kanbyte:prompts-init` and the Restore-default doors copy stock content
//! INTO the project files.

use std::path::PathBuf;

use crate::application::settings::SettingsService;
use crate::domain::Stage;

/// The embedded stock prompts — one per stage, keyed by stage. The files at
/// `kanbyte/prompts/` are the source of truth (the same ones the payload ships
/// and `prompts-init` materializes); `include_str!` bakes them into the
/// binary so the fallback can never be missing.
const STOCK_PROMPTS: [(Stage, &str); 6] = [
    (Stage::Brief, include_str!("../../prompts/brief.md")),
    (Stage::Spec, include_str!("../../prompts/spec.md")),
    (Stage::Tasks, include_str!("../../prompts/tasks.md")),
    (Stage::Review, include_str!("../../prompts/review.md")),
    (Stage::Test, include_str!("../../prompts/test.md")),
    (Stage::Done, include_str!("../../prompts/done.md")),
];

/// The stage's lowercase file name (the API stage string — `brief`, `spec`,
/// …; the stock and project files share it).
fn stage_file_name(stage: Stage) -> &'static str {
    match stage {
        Stage::Brief => "brief",
        Stage::Spec => "spec",
        Stage::Tasks => "tasks",
        Stage::Review => "review",
        Stage::Test => "test",
        Stage::Done => "done",
    }
}

/// The embedded stock prompt for a stage (never missing — the six files are
/// compiled in).
pub fn stock_prompt(stage: Stage) -> &'static str {
    STOCK_PROMPTS
        .iter()
        .find(|(candidate, _)| *candidate == stage)
        .map(|(_, content)| *content)
        .expect("every stage has a stock prompt")
}

/// Where a stage's prompt resolves from — the source badge (settings UI +
/// API): `project` = the project-committed file is in use, `default` = the
/// embedded stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptSource {
    Project,
    Default,
}

impl PromptSource {
    pub fn as_str(self) -> &'static str {
        match self {
            PromptSource::Project => "project",
            PromptSource::Default => "default",
        }
    }
}

/// A resolved stage prompt: the content plus its source.
#[derive(Clone, Debug)]
pub struct ResolvedStagePrompt {
    pub content: String,
    pub source: PromptSource,
}

/// The project's prompt directory (`<project_dir>/kanbyte/prompts/`).
pub fn project_prompts_dir(project_dir: &str) -> PathBuf {
    PathBuf::from(project_dir).join("kanbyte").join("prompts")
}

/// A stage's project prompt file path (`<project_dir>/kanbyte/prompts/<stage>.md`).
pub fn project_prompt_path(project_dir: &str, stage: Stage) -> PathBuf {
    project_prompts_dir(project_dir).join(format!("{}.md", stage_file_name(stage)))
}

/// Resolve a stage's prompt: the project file when present and non-blank,
/// else the embedded stock (source `default`). `project_dir` unset ⇒ stock.
/// Uncached — read per use.
pub async fn resolve(stage: Stage) -> laravel::Result<ResolvedStagePrompt> {
    let project_dir = SettingsService::new().project_dir().await?;
    if let Some(project_dir) = project_dir {
        let path = project_prompt_path(&project_dir, stage);
        if let Ok(content) = std::fs::read_to_string(&path)
            && !content.trim().is_empty()
        {
            return Ok(ResolvedStagePrompt {
                content,
                source: PromptSource::Project,
            });
        }
    }
    Ok(ResolvedStagePrompt {
        content: stock_prompt(stage).to_string(),
        source: PromptSource::Default,
    })
}

/// Write a stage's project prompt file (creating the directory as needed) —
/// the write endpoint's door and the restore-default copy. Fails 500 on an
/// I/O error (the project directory must exist and be writable).
pub fn write_project_prompt(project_dir: &str, stage: Stage, content: &str) -> laravel::Result<()> {
    let path = project_prompt_path(project_dir, stage);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| laravel::abort_with(500, format!("could not create {}: {error}", dir.display())))?;
    }
    std::fs::write(&path, content)
        .map_err(|error| laravel::abort_with(500, format!("could not write {}: {error}", path.display())))
}
