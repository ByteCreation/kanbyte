# Proposal: Project-Committed Stage Prompt Files

## Why

KanByte's stage prompts — the briefings delivered to the lifetime agent at every
stage trigger — are today **hard-coded in the database**: six chain-era strings
(`FLOW_SEED_PROMPTS`, seeded by `kanbyte:seed-prompts`) describing roster
archival, successor-ticket creation, and "generate an openspec entry" phrasing
that the single-ticket lifecycle has already outgrown (HANDOFF residue R2). A
user who wants to change what an agent is told at a stage has no supported path
short of database surgery, and the wording cannot follow the project it runs in.

The owner's direction: KanByte is a tool used **inside software development
projects**, and those projects should be able to own their agent briefings. The
prompts should live as **markdown files committed to the project** — editable by
anyone, versioned by the project's own git, paired with any project — while
kanbyte still ships **working stock defaults** out of the box and offers a
**restore-to-default** door (by copying the stock files back into place, and
from Settings). Customization must be zero-friction at start (stock defaults)
and grow as the project customizes-as-they-go (committed files winning over
defaults).

## What Changes

- **A committable prompt-file structure.** Project stage prompts live at
  `<project_dir>/kanbyte/prompts/<stage>.md` — one markdown file per stage
  (brief, spec, tasks, review, test, done), committed to the project and managed
  by its version control. A non-blank file overrides the default; a missing
  directory or blank file falls through, so a project starts from stock with no
  setup at all.
- **Stock defaults within the app.** Six stock prompt files are authored into
  `kanbyte/prompts/` (app tree), re-written for the single-ticket lifecycle
  (no chain residue), embedded into the binary via `include_str!`, and shipped
  in the packaged payload (`.kanbyte/app/prompts/`) so the manual "copy the
  defaults into your paths" door works out of the box.
- **File resolution replaces the DB store.** `deliver_stage_prompt` resolves
  each stage's prompt as *project file (non-blank) → embedded stock*, read per
  use (no cache — a hand-edited or git-pulled file reaches the next trigger
  without a restart). The `stage_prompts` table goes inert (forward-only: table
  and migration stay, rows untouched); the DB store, its seeder command
  (`kanbyte:seed-prompts` → replaced by `kanbyte:prompts-init`), and the
  `stage_prompt_version_appended` event kind are retired.
- **Write + restore doors.** New `PUT /api/prompts/{stage}` (write the project
  file) and `POST /api/prompts/{stage}/restore-default` (write the stock content
  into the project file — the API equivalent of copying the defaults in), behind
  a new `prompts:write` scope. `GET /api/prompts/{stage}/versions` is retired —
  the project's git history is the version log. The read endpoints gain a source
  badge (`project` / `default`) and drop the DB `version` field.
- **Editable in Settings.** A dedicated **Stage prompts** section (rendered
  before Developer, preserving the Developer-last invariant) lists the six
  stages with their source, a markdown editor per stage, Save, and Restore
  default — all through the same parity endpoints (no human-only path).
- **kanbyte.env wording reconciled.** The example file's "GITIGNORED" framing is
  reconciled with the owner's stated model: kanbyte.env carries no secrets (D5)
  and is intended to be committed in user projects; kanbyte's own dev repo keeps
  its instance gitignored.

## Impact

- **Affected specs (this change's deltas):**
  - `stage-prompts` — NEW capability: the prompt-file structure, resolution
    (project over stock, uncached), stock defaults + payload shipping, restore
    semantics, the write/restore parity endpoints, and `kanbyte:prompts-init`.
  - `agent-integration` — REMOVED "Versioned stage prompts" (DB storage +
    versioning superseded by project-committed files; history moves to git);
    MODIFIED "Stage triggers prompt the lifetime agent" (delivery source becomes
    the resolved prompt — stacked on the redesign change's wording) and "Live
    stage-execution spawn" (drops the dangling "versioned" wording — based on
    current main, re-anchored by the redesign's implementation; the redesign delta
    does not touch it).
  - `settings` — ADDED the Stage prompts section; MODIFIED the kanbyte.env
    requirement's gitignore clause to the owner's commit intent.
  - `history-and-event-log` — MODIFIED "Append-only event capture" to drop
    "stage prompt version append" (the kind is retired; git is the audit trail).
  - `platform-and-testing` — MODIFIED "Self-contained packaging": the payload
    carries `prompts/` (the stock files) alongside the binary, assets, and views.
- **STACKING DEPENDENCY:** `redesign-single-ticket-lifecycle` must promote
  **first**. Its delta rewords "Stage triggers prompt the lifetime agent"
  (chain→ticket) and "Append-only event capture"; this change's MODIFIED blocks
  for those two requirements are written against the redesign's wording, not the
  current main specs.
- **API surface (E-gate):** prompts endpoints change shape (source badge, no
  version), the versions endpoint is removed, two write endpoints + the
  `prompts:write` scope are added — `docs/parity-matrix.md` + `docs/AGENT_API.md`
  must be updated in the same change (`tests/parity_matrix_coverage.rs` fails
  the build on drift).
- **GLOSSARY** — "Stage prompt", "Stage prompt seed", "Event / event log", and
  "Ticketless event" re-anchored in place (the redesign's owner-approved
  in-place precedent); `prompts:write` added to the scoped-token vocabulary.
- **Code:** new `kanbyte/prompts/*.md` + embedded stock module + file resolver;
  `live_spawn.rs` delivery rewire; `prompts.rs` handlers + routes; new
  `prompts:write` scope; `kanbyte:prompts-init` console command; settings page
  section; DB store / seeder / event-kind retirement (table stays inert).
- **Out of scope:** the `.kanbyte/` wholesale-gitignore strategy (platform-and-
  testing) stays as-is — prompt files live outside `.kanbyte/` and are
  committable with no ignore change; the deeper install-default gitignore
  reconciliation (if the owner wants committed config to be the default) is a
  follow-up. No new settings registry keys (prompts are files, not kanbyte.env
  entries). No change to the stage→prompt delivery mapping
  (`execution_prompt_stage`) — only the prompt's source.