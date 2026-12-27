# Spec Delta

## Purpose

The project-committed markdown prompt files that drive every stage's LLM
briefing: their committed layout, the resolution order (project file over the
app's stock default, read per use), the stock defaults shipped with the app, the
restore-to-default doors, and the write/restore parity endpoints plus the
materialization command.

## ADDED Requirements

### Requirement: Project stage prompt files

kanbyte SHALL read each stage's agent prompt from a project-committed markdown
file at `<project_dir>/kanbyte/prompts/<stage>.md` — the six stages brief, spec,
tasks, review, test, done. The files are committed to the project and managed by
the project's version control. A file that exists and is non-blank customizes
its stage; the directory sits outside the gitignored `.kanbyte/` vendor subtree,
so the files are committable with no gitignore change.

#### Scenario: A project file customizes its stage

- **WHEN** a project's prompt file for a stage exists and is non-blank
- **THEN** kanbyte uses that file's content as the stage's prompt

#### Scenario: A missing directory falls through to stock

- **WHEN** a project has no `kanbyte/prompts` directory
- **THEN** every stage resolves to the app's stock default (zero setup)

#### Scenario: A blank file is unset

- **WHEN** a stage's project prompt file is blank
- **THEN** the stage resolves to the app's stock default

### Requirement: Resolution — project file over stock, read per use

Each stage prompt SHALL resolve as: the project's prompt file (when present and
non-blank) → the app's stock default. Resolution SHALL be uncached — the file is
read per use, so a hand-edited or git-pulled prompt file reaches the next stage
trigger without a restart and without a cache flush. With `project_dir` unset,
every stage resolves stock.

#### Scenario: An edit reaches the next trigger

- **WHEN** a user edits a project prompt file and a stage trigger fires
- **THEN** the delivered prompt is the edited content, with no restart and no flush

#### Scenario: The project file wins over stock

- **WHEN** both a non-blank project file and the stock default exist for a stage
- **THEN** resolution uses the project file

### Requirement: Stock default prompts ship with the app

kanbyte SHALL carry six stock stage prompt files (one per stage), authored for
the single-ticket lifecycle, embedded into the binary and shipped in the
packaged payload at `.kanbyte/app/prompts/`. Every stage SHALL work out of the
box with zero project prompt files.

#### Scenario: A fresh project runs on stock

- **WHEN** a project with no prompt files fires a stage trigger
- **THEN** the delivered prompt is the app's stock default for that stage

#### Scenario: The payload carries the stock files

- **WHEN** a release is packaged
- **THEN** the payload includes the stock prompt files (the manual restore source)

### Requirement: Restore default re-materializes the stock

Restoring a stage's default SHALL write the stock content INTO the project's
prompt file — the file remains, so it stays visible and diffable in git. The
manual door is copying the stock files from the app into the project's paths;
the Settings and API doors perform the same copy programmatically.

#### Scenario: Settings restore writes the stock content

- **WHEN** the user activates Restore default on a stage
- **THEN** the project's prompt file holds the stock content

#### Scenario: Manual copy restores the defaults

- **WHEN** the user copies the stock files into the project's prompt directory
- **THEN** those stages resolve to the stock content

### Requirement: Prompt write and restore parity endpoints

Stage prompts SHALL be readable (`GET /api/prompts`, `GET /api/prompts/{stage}`
— resolved content plus a `project`/`default` source) and writable (`PUT
/api/prompts/{stage}` writes the project file; `POST /api/prompts/{stage}/restore-default`
writes the stock) through parity endpoints behind `prompts:read` / `prompts:write`.
`GET /api/prompts/{stage}/versions` SHALL be retired — the project's git history
is the version log. There SHALL be no human-only path.

#### Scenario: An agent writes through the API

- **WHEN** an agent with `prompts:write` PUTs content for a stage
- **THEN** the project's file is written and a subsequent GET reflects it

#### Scenario: Insufficient scope is refused

- **WHEN** a token without `prompts:write` PUTs a prompt
- **THEN** the request is refused with 403 and no state change occurs

#### Scenario: The versions endpoint is gone

- **WHEN** a client GETs `/api/prompts/{stage}/versions`
- **THEN** the route no longer exists (404)

### Requirement: Prompt materialization command

kanbyte SHALL provide `kanbyte:prompts-init`, materializing the stock prompt
files into the project's prompt directory (target: the `project_dir` setting or
an explicit path argument). It SHALL be idempotent (skipping existing files) and
support `--force` to overwrite (restore to default). It replaces the retired
`kanbyte:seed-prompts`.

#### Scenario: init creates the stock files

- **WHEN** `kanbyte:prompts-init` runs against a project
- **THEN** the six stock files exist in the project's prompt directory

#### Scenario: A re-run is idempotent

- **WHEN** the command runs again
- **THEN** existing project files are left untouched

#### Scenario: --force restores the defaults

- **WHEN** the command runs with `--force`
- **THEN** existing project files are overwritten with the stock content