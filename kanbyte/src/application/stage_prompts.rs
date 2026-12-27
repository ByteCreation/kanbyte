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
//!
//! The per-stage MODEL persists in the same file (refine-settings-prompts-
//! and-stage-models F1-A): a YAML `model:` frontmatter key in a leading
//! `---` block. Resolution STRIPS the frontmatter — `content` is the body,
//! the delivered prompt is content-only (the frontmatter never reaches the
//! agent) — and the read paths serve content + model separately. The pane's
//! model select is a STRUCTURED field (the textarea edits content; the
//! select edits the model); unset (no frontmatter / blank key) falls through
//! to the existing pin chain. Restore is CONTENT-ONLY (F3-i): it writes the
//! stock content but PRESERVES the file's model selection.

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

/// A resolved stage prompt: the content (the BODY — frontmatter stripped),
/// its source, and the stage's selected model (the frontmatter `model:` key;
/// `None` when unset — no frontmatter / blank key, or the stock source).
#[derive(Clone, Debug)]
pub struct ResolvedStagePrompt {
    pub content: String,
    pub source: PromptSource,
    pub model: Option<String>,
}

/// The project's prompt directory (`<project_dir>/kanbyte/prompts/`).
pub fn project_prompts_dir(project_dir: &str) -> PathBuf {
    PathBuf::from(project_dir).join("kanbyte").join("prompts")
}

/// A stage's project prompt file path (`<project_dir>/kanbyte/prompts/<stage>.md`).
pub fn project_prompt_path(project_dir: &str, stage: Stage) -> PathBuf {
    project_prompts_dir(project_dir).join(format!("{}.md", stage_file_name(stage)))
}

/// The F1-A frontmatter contract (refine-settings-prompts-and-stage-models):
/// a leading `---` block carrying a `model:` key —
/// `---\nmodel: <providerID/modelID>\n---\n\n<content>`. Returns the model
/// (trimmed; `None` when the key is absent or blank) and the BODY (the file
/// minus the frontmatter block and the single blank separator line the write
/// format emits).
///
/// The parse is minimal and deterministic: the file must open with `---\n`,
/// the block runs to the first line that is exactly `---`, and the block must
/// carry a `model:` line — a `---` block WITHOUT a model key is NOT frontmatter
/// (the whole file stays content), so a markdown file opening with a thematic
/// break or a heading fence is never eaten. The first `model:` line wins; the
/// value is trimmed (a blank value reads as unset). LF-only (the write format
/// is LF); a file ending exactly at the fence without a trailing newline is
/// not frontmatter (the write format always emits one).
fn parse_frontmatter(raw: &str) -> (Option<String>, String) {
    let Some(after_open) = raw.strip_prefix("---\n") else {
        return (None, raw.to_string());
    };
    let lines: Vec<&str> = after_open.split('\n').collect();
    let Some(closing) = lines.iter().position(|line| *line == "---") else {
        return (None, raw.to_string());
    };
    // The gate: the block must CARRY a `model:` line (a block without one is
    // not kanbyte frontmatter — the markdown-safety rule above). The value is
    // then trimmed; a BLANK value reads as unset (the spec's "no frontmatter
    // / blank `model:` key" rule — the block still strips).
    if !lines[..closing].iter().any(|line| line.starts_with("model:")) {
        return (None, raw.to_string());
    }
    let model = lines[..closing]
        .iter()
        .find_map(|line| line.strip_prefix("model:"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let joined = lines[closing + 1..].join("\n");
    let body = joined.strip_prefix('\n').unwrap_or(&joined).to_string();
    (model, body)
}

/// Resolve a stage's prompt: the project file when present and non-blank,
/// else the embedded stock (source `default`). `project_dir` unset ⇒ stock.
/// The project file's frontmatter is STRIPPED — `content` is the body and
/// `model` the `model:` key (the stock source never carries a model).
/// Uncached — read per use.
pub async fn resolve(stage: Stage) -> laravel::Result<ResolvedStagePrompt> {
    let project_dir = SettingsService::new().project_dir().await?;
    if let Some(project_dir) = project_dir {
        let path = project_prompt_path(&project_dir, stage);
        if let Ok(content) = std::fs::read_to_string(&path)
            && !content.trim().is_empty()
        {
            let (model, body) = parse_frontmatter(&content);
            return Ok(ResolvedStagePrompt {
                content: body,
                source: PromptSource::Project,
                model,
            });
        }
    }
    Ok(ResolvedStagePrompt {
        content: stock_prompt(stage).to_string(),
        source: PromptSource::Default,
        model: None,
    })
}

/// Write a stage's project prompt file (creating the directory as needed) —
/// the write endpoint's door and the restore-default copy. When a model is
/// set, the file carries the F1-A frontmatter block ahead of the content;
/// unset writes the content WITHOUT a frontmatter block (the whole-file write
/// strips any existing one — an unset model IS the cleared state). Fails 500
/// on an I/O error (the project directory must exist and be writable).
pub fn write_project_prompt(
    project_dir: &str,
    stage: Stage,
    content: &str,
    model: Option<&str>,
) -> laravel::Result<()> {
    let path = project_prompt_path(project_dir, stage);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| laravel::abort_with(500, format!("could not create {}: {error}", dir.display())))?;
    }
    let file = match model {
        Some(model) => format!("---\nmodel: {model}\n---\n\n{content}"),
        None => content.to_string(),
    };
    std::fs::write(&path, file)
        .map_err(|error| laravel::abort_with(500, format!("could not write {}: {error}", path.display())))
}
