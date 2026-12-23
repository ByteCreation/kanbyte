# Spec Delta

## Purpose

Makes kanbyte's config FILE-DRIVEN: `kanbyte.env` becomes the single source of truth for every setting (the db-override layer and the env tier for settings keys retire), read once into a process-wide cache with write-through saves and a manual flush; adds model discovery proxied through kanbyte, the first-start onboarding (web wizard + CLI) with its min config set, and the `project_dir` key.

## ADDED Requirements

### Requirement: kanbyte.env — the single source of truth

kanbyte SHALL store every setting in a `kanbyte.env` file — `.kanbyte/kanbyte.env` (in-project) or `kanbyte/kanbyte.env` (active-dev, app root) — discovered relative to the CWD, with a `KANBYTE_CONF` env override. Flat `key = value` format (`#` comments, first-`=` split, raw trimmed values), gitignored, with a committed `kanbyte.env.example` documenting the shape. The Settings UI, the parity API, the wizard, and the CLI all read and write this file — it IS the settings storage.

#### Scenario: A project carries its kanbyte config

- **WHEN** a project adopts kanbyte and completes onboarding
- **THEN** `.kanbyte/kanbyte.env` holds the project's settings, gitignored like a vendor file, with `kanbyte.env.example` documenting the shape in the repo

#### Scenario: The same codebase, both layouts

- **WHEN** kanbyte runs from its source repo and from a project's `.kanbyte/`
- **THEN** each finds its own kanbyte.env relative to its CWD (the app root / the `.kanbyte/` root) with no mode flag and no code branch

### Requirement: Resolution — kanbyte.env over defaults

Settings SHALL resolve kanbyte.env → built-in default, read from the process-wide cache (NOT a per-request file read). The db-override layer and the env tier for settings keys are RETIRED; framework infrastructure (APP_KEY, DATABASE_URL, APP_BASE_PATH) and env-only secrets stay env-owned. Source badges become `file` / `default`; `DELETE /api/settings/{key}` removes the file entry (falling back to the default); secret keys stay env-only and valueless (PUT/DELETE ⇒ 404).

#### Scenario: A saved setting persists in the file

- **WHEN** a user saves a setting through the UI or the API
- **THEN** the value lands in kanbyte.env, resolves with source `file`, and survives a restart — read back from the file, not the database

#### Scenario: An optional key is cleared

- **WHEN** DELETE removes an optional key's entry (e.g. the model pin)
- **THEN** resolution falls to the built-in default (or unset — the server default applies) and the audit records the transition

### Requirement: One-shot first-load migration (db overrides + env seeding)

Existing db overrides SHALL migrate into kanbyte.env ONE-SHOT at the first load with no kanbyte.env file present (the dev instance's `theme=db:dark` lands as `theme=dark`); kanbyte.env SHALL ALSO be seeded from the ENV settings keys present in the process environment at that first load (secrets excluded — they stay env-only). The db store and the settings env tier are then retired — unused, forward-only schema untouched. A fresh install with neither starts empty → first-start onboarding.

#### Scenario: The dev instance keeps its theme

- **WHEN** the dev instance (a `theme=db:dark` override, no kanbyte.env) starts after this change lands
- **THEN** the migration writes `theme = dark` into kanbyte.env once, the override stops being consulted, and the dark theme stands

#### Scenario: The dev instance keeps its env-tier settings

- **WHEN** the dev instance (env carries `KANBYTE_LIVE_SPAWN=true`, `OPENCODE_API_URL`, `OPENCODE_MODEL`; no kanbyte.env) starts after this change lands
- **THEN** the first load seeds kanbyte.env from those env keys (secrets excluded), all three resolve source `file` with the dev values, and nothing silently flips — the endpoint stays 49374, the model pin stands, the cost gate stays on

#### Scenario: A fresh install has nothing to migrate

- **WHEN** an in-project install starts with an empty database, no kanbyte.env file, and no settings env keys
- **THEN** no migration runs, kanbyte.env starts empty, and first-start onboarding prompts

### Requirement: Config cache — read once, write through, flush manually

kanbyte.env SHALL be parsed ONCE into a process-wide cache at first access; every save (UI, API, wizard, CLI) SHALL write atomically (tmp file + rename, same dir) and refresh the cache (write-through). A Developer-group flush re-reads the file from disk. A missing/corrupt file degrades leniently — warned, unparseable lines skipped, invalid values fall to the default — never a boot failure. NO file watcher: read-once + manual flush only; the single-process assumption holds.

#### Scenario: A hand edit reaches the running app

- **WHEN** an operator edits kanbyte.env by hand and presses the Developer flush
- **THEN** the cache re-reads the file and subsequent resolutions reflect the edit without a restart

#### Scenario: A corrupt line does not brick the app

- **WHEN** kanbyte.env carries an unparseable line at startup
- **THEN** the line is warned and skipped, every other key resolves, and the app boots

### Requirement: Flush-cache endpoint and button

`POST /api/settings/flush-cache` (settings:write) SHALL re-read kanbyte.env into the cache and answer `{reloaded, warnings}`. The Settings page's Developer group carries the flush-config-cache button (testid `settings-flush-cache`).

#### Scenario: The button re-syncs the cache

- **WHEN** the flush button is pressed
- **THEN** the endpoint re-reads the file, the response reports what loaded (and any warnings), and the next resolutions read the refreshed cache

### Requirement: Model discovery proxied through kanbyte

kanbyte SHALL expose `GET /api/models` (settings:read) — a server-side proxy of the OpenCode server's model listing, queried with the project directory as the location and carrying the server's default model; `OPENCODE_PASSWORD` stays env-only server-side (the browser never calls OpenCode directly). Unreachable or empty answers degrade gracefully — never a dead end. The wizard and the Settings page present the discovered models; the choice saves to `opencode_model` and is used at spawn.

#### Scenario: First-start picks a model from the list

- **WHEN** the wizard queries discovery with the entered endpoint + project dir
- **THEN** the available models render for choice, the selection saves to `opencode_model`, and spawned sessions run on it

#### Scenario: The server is down — no dead end

- **WHEN** discovery finds the OpenCode server unreachable or returns an empty list
- **THEN** the UI says so, offers the server default (when readable) and manual entry, and onboarding can still complete

#### Scenario: An empty listing for the entered dir warns

- **WHEN** discovery returns an empty list for the entered project_dir (a typo'd or stale directory — nonexistent dirs answer empty)
- **THEN** the UI warns the listing is empty FOR THAT DIRECTORY, offers the server default and manual entry, and onboarding can still complete

### Requirement: First-start onboarding — wizard AND CLI

First start (kanbyte.env missing) SHALL prompt onboarding through BOTH doors: a web setup wizard at `/setup` (auto-redirect on first start, skippable — the board is never hard-gated) and a `kanbyte:setup` CLI command. Both collect the MIN SET — project directory, OpenCode endpoint, model (via discovery) — warn about the env-only secrets (OPENCODE_PASSWORD, KANBYTE_SEED_TOKEN), and leave `live_spawn` OFF. Both write through the same atomic write-through path.

#### Scenario: A fresh in-project install is onboarded

- **WHEN** a fresh in-project deployment starts with no kanbyte.env
- **THEN** the browser lands on /setup, the min set is collected, kanbyte.env is written, and the board is usable

#### Scenario: The CLI mirrors the wizard

- **WHEN** an operator runs `kanbyte:setup` instead
- **THEN** the same min set is collected interactively (existing values prefilled) and written through the same path — idempotent on re-run

#### Scenario: Skipping acknowledges first start

- **WHEN** the operator skips the wizard without completing the min set
- **THEN** an empty/partial kanbyte.env is written (acknowledging first start), the redirect stops, and the board stays usable — agent readiness stays owned by the live_spawn gate

### Requirement: project_dir — the project docroot setting

The settings registry and kanbyte.env SHALL carry a `project_dir` setting (Text; a non-empty ABSOLUTE path): the directory all agent work defaults output to — the docroot of whatever kanbyte is set to work on. It saves to kanbyte.env (source `file`) and resolves through the cache.

#### Scenario: The docroot is configured once

- **WHEN** onboarding (or Settings) saves the project directory
- **THEN** `project_dir` lands in kanbyte.env and every consumer reads it from the cache per use