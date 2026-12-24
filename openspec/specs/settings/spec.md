# settings Specification

## Purpose

Kanbyte's single configuration home: the settings surface (a master-detail shell — vertical section nav, per-section panes, draft-then-save editing, search, and the name-left/control-right row layout) and its parity API, through which runtime configuration — file-driven from `kanbyte.env` as the single source of truth — is read, set, cleared, and audited through the SAME doors for humans and agents.

## Requirements

### Requirement: Developer settings section

The settings registry SHALL carry a **Developer** group — the designated home for developer-facing settings — rendered as the LAST section of the settings nav (after Agents), preserving the existing sections' relative order. The `live_spawn` item SHALL render in the Developer section instead of Agent runtime. Future developer-facing keys SHALL join the group through registry group metadata alone, with no shell change.

#### Scenario: Live spawn renders under Developer

- **WHEN** the user opens the settings page
- **THEN** the nav shows the Developer section as its last item (Appearance remains the default-on-arrival section), and the `live_spawn` row renders in the Developer pane — not in the Agent runtime pane

#### Scenario: A future developer-facing key joins via metadata

- **WHEN** a key is registered with the Developer group in the registry
- **THEN** it appears in the Developer pane with no shell change (data-driven nav)

#### Scenario: The parity surface carries the move

- **WHEN** an agent reads `GET /api/settings`
- **THEN** `live_spawn`'s `group` is `Developer` and the response shape is unchanged — no new endpoint, scope, or event is introduced

#### Scenario: Helper text follows the move

- **WHEN** the Developer and Agent runtime panes render
- **THEN** the Developer pane shows its description line, and the Agent runtime helper text no longer mentions the moved spawn gate

### Requirement: URL-addressable settings sections (deep links)

The settings page's selected section SHALL be reflected in the URL as the query parameter `section`, whose value is the group's slug (lowercase group name, spaces → hyphens). Landing on `/settings?section=<slug>` with a slug matching a registry group SHALL activate that section; an unknown or missing `section` SHALL fall back to the default first section without error. Selecting a nav item SHALL update the URL client-side without a server round-trip.

#### Scenario: A deep link lands on a section

- **WHEN** the user opens `/settings?section=developer`
- **THEN** the Developer pane is active and the nav marks Developer

#### Scenario: Selecting a section reflects in the URL

- **WHEN** the user clicks a nav item
- **THEN** the URL's `section` parameter becomes that group's slug, with no page reload and no server request (a history replace — no history entry is added)

#### Scenario: An unknown section falls back

- **WHEN** the URL carries a `section` value that matches no registry group
- **THEN** the default first section (Appearance) is active and no error is surfaced

#### Scenario: The selection survives a save

- **WHEN** the user saves a change in a section and the page reloads
- **THEN** the same section is active after the reload

#### Scenario: Parity surface unchanged

- **WHEN** this change is exercised
- **THEN** every write travels the existing `PUT`/`DELETE /api/settings/{key}` endpoints, the server serves `/settings` identically with or without the `section` parameter (items remain server-resolved props — thin client), the settings-local filter stays out of the URL, and the parity matrix's settings mapping stays valid

### Requirement: kanbyte.env — the single source of truth

kanbyte SHALL store every setting in a `kanbyte.env` file — `.kanbyte/kanbyte.env` (in-project) or `kanbyte/kanbyte.env` (active-dev, app root) — discovered relative to the CWD, with a `KANBYTE_ENV` env override. Flat `key = value` format (`#` comments, first-`=` split, raw trimmed values), gitignored, with a committed `kanbyte.env.example` documenting the shape. The Settings UI, the parity API, the wizard, and the CLI all read and write this file — it IS the settings storage.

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

### Requirement: Settings header top-right controls

The settings header SHALL gain a right-aligned control group at its top-right holding the theme toggle and the close control, with the close control furthest right (mirroring the board header's order). The existing left-side content — the "← Board" button, the "Settings" heading, and the helper span — SHALL remain unchanged.

#### Scenario: The header's right group renders

- **WHEN** the /settings page loads
- **THEN** the theme toggle and the close control are visible in the header's top-right group, the close control is furthest right, and the left side (← Board, heading, helper span) is unchanged

### Requirement: Close control returns to the board

The settings header's close control SHALL be a keyboard-operable button (a real `<button>`) rendering the project's existing X icon, labelled "Close settings" with a stable testid (`settings-close`), and SHALL navigate to the board — the same `router.visit('/')` behaviour as the "← Board" button, which stays in place.

#### Scenario: Activating the close control loads the board

- **WHEN** the user clicks or keyboard-activates the close control
- **THEN** the board loads (the app URL becomes `/`), exactly as the "← Board" button does, and the ← Board button itself is unchanged

### Requirement: Theme quick access mirrors the board toggle

The settings header's theme toggle SHALL mirror the board's contract: the icon shows the target theme (sun → light, moon → dark), `aria-label`/`title` are conditional on the current theme, `aria-pressed` carries the dark state, and the toggle writes optimistically through the EXISTING `PUT /api/settings/theme` with revert + surfaced error on failure (`lib/theme`). The Appearance pane's theme row stays — the header toggle is additive quick access. No endpoint/scope/event changes.

#### Scenario: The header toggle flips the theme

- **WHEN** the user activates the header theme toggle
- **THEN** a `PUT /api/settings/theme` request fires (optimistic), the applied theme flips, and the control's icon/`aria-pressed` update; on failure the theme reverts and the error is surfaced

#### Scenario: The Appearance theme row coexists

- **WHEN** the Appearance pane renders
- **THEN** its theme row is still present and saves through the pane — the header toggle neither removes nor replaces it

### Requirement: Configuration page

The app SHALL provide a settings page reachable from the board, listing every configurable item in groups, each showing its effective value, its source (`db` / `env` / `default`), its validation rules, and how it takes effect. Secret-backed items SHALL be listed with a masked/absent value and an "edit via environment" note — never with their value.

#### Scenario: Reading the settings page

- **WHEN** the user opens the settings page
- **THEN** each configurable item shows its effective value, its source, and its take-effect semantics, and secret items show no value

#### Scenario: An item has no override

- **WHEN** a setting has no db override and no env value
- **THEN** the page shows the built-in default with source `default`

### Requirement: Settings override store and resolution order

Configurable settings SHALL persist as db overrides on the portable SQLite volume, and every consumer SHALL resolve a setting as db override → env value → built-in default. Environment values SHALL remain the floor and the portability contract; no host-specific path SHALL be baked in.

#### Scenario: Override wins over env

- **WHEN** an env value exists and the user sets a db override for the same key
- **THEN** consumers read the db override, and clearing the override restores the env value

#### Scenario: Fresh environment

- **WHEN** the app runs on a host with no db overrides
- **THEN** every setting resolves to its env value or built-in default, exactly as before this change

### Requirement: Settings changes are audited

Every set or clear of a setting SHALL append a `config_changed` event to the append-only event log carrying `{key, old_value, new_value, old_source, new_source}` with the request's actor channel. The event log SHALL never be edited or deleted for settings history.

#### Scenario: A human changes a setting

- **WHEN** the user sets `live_spawn` to true from the settings page
- **THEN** a `config_changed` event is logged with actor `human-UI` and the old/new values and sources

### Requirement: Settings parity API

Settings SHALL be readable and writable through parity endpoints — `GET /api/settings`, `PUT /api/settings/{key}`, `DELETE /api/settings/{key}` — behind the scoped-token middleware with new scopes `settings:read` / `settings:write`; no bearer token SHALL resolve to the `human-UI` channel with every scope. There SHALL be no human-only settings path. Unknown keys SHALL yield 404; invalid values SHALL yield 422.

#### Scenario: An agent changes a setting

- **WHEN** an Overseer-Agent token with `settings:write` PUTs a valid value
- **THEN** the override is stored, a `config_changed` event is logged with that agent's channel, and a subsequent GET reflects the new effective value

#### Scenario: Insufficient scope

- **WHEN** a token without `settings:write` PUTs a setting
- **THEN** the request is refused with 403 and no state change occurs

### Requirement: Secrets are never configurable through settings

Secret-backed credentials (e.g. `OPENCODE_PASSWORD`) SHALL NOT be read into the settings store, served by any endpoint, or writable through PUT/DELETE. The settings page SHALL list them (if listed at all) with no value and an "edit via environment" note.

#### Scenario: Attempting to write a secret key

- **WHEN** any actor PUTs to a secret-backed key
- **THEN** the request is refused (404) and no value is stored or logged

### Requirement: Page configuration is runtime-only

Every configurable item SHALL take effect live (read per use, no restart). Deployment-level values (bind address, published ports, app URL, app key, database/volume paths) SHALL be excluded from the settings surface and remain env-owned per DEPLOYMENT.md.

#### Scenario: A restart-required value is requested

- **WHEN** an actor looks for a deployment-level value (e.g. the published port) on the settings surface
- **THEN** it is absent from the registry, and the documented env procedure is the only path

### Requirement: Agents group is reserved for gap G4

The settings registry SHALL be group-extensible; the Agents group (gap G4 avatar source / agent-assignment defaults) is a reserved namespace (`agent.*`) with NO implemented items in this change — the identity data model it needs lands with the G4 change.

#### Scenario: Registry extension point

- **WHEN** the G4 change adds the agent-identity model
- **THEN** it registers `agent.*` items and a group on the same registry with no structural change to the settings surface

### Requirement: Settings shell with section navigation

The settings page SHALL render as a master-detail shell: a vertical section navigation — one item per registry group, in registry order — plus one content pane for the active section. Selecting a nav item SHALL show its pane; the active item SHALL be visually distinct and marked for assistive technology. New registry groups SHALL appear in the nav without shell changes.

#### Scenario: Navigating sections

- **WHEN** the user selects a different section in the nav
- **THEN** its pane renders with the section's items, and the nav marks the active section

#### Scenario: A new group is added to the registry

- **WHEN** the registry gains a group
- **THEN** the nav shows it and its pane renders its items, with no shell change

### Requirement: Section panes with helper text

Each pane SHALL show the group label as its heading and the group's description as helper text when present, and its items with their source badge, validation, and take-effect. Secret items SHALL stay locked valueless with an "edit via environment" note.

#### Scenario: Pane rendering

- **WHEN** a section with a description and a secret item renders
- **THEN** the heading + helper line show, items carry their metadata, and the secret item shows no value

### Requirement: Draft-then-save editing

Pane fields SHALL render as editable drafts (input or select per the item's type). The pane footer SHALL offer Cancel (discards all drafts, no requests) and Save (for each draft differing from its resolved value, one `PUT /api/settings/{key}` — one `config_changed` event per changed key; successful saves stand on partial failure). Per-row Clear override SHALL remain available while a db override exists.

#### Scenario: Saving a section

- **WHEN** the user edits two items in a pane and presses Save
- **THEN** one PUT fires per changed item, each logs its `config_changed` event, and the page reloads showing the new effective values

#### Scenario: Cancel discards drafts

- **WHEN** the user edits drafts and presses Cancel
- **THEN** all drafts revert to their resolved effective values with no requests sent

#### Scenario: Partial save failure

- **WHEN** one item's PUT fails during a section save
- **THEN** the successful saves stand, the failure toasts with the API's message, and that draft stays for correction

### Requirement: Settings-local search

The settings page SHALL offer a filter input above the section nav that filters the nav and pane contents by item label, key, or effective value (case-insensitive); sections with no matching items SHALL be filtered from the nav while filtering is active.

#### Scenario: Filtering to a setting

- **WHEN** the user types "heartbeat" in the settings filter
- **THEN** only the matching item(s) and their sections remain visible, with the match highlighted

### Requirement: Existing settings invariants are preserved

The redesign SHALL NOT regress the settings capability's requirements: effective value + source (db/env/default) + validation + take-effect per item; secrets valueless; resolution order displayed via the source badge; the back-to-board affordance; thin-client rendering (server-resolved props, reload after writes, shared toast channel); and the unchanged parity surface (same endpoints, scopes, events — no new endpoint is introduced by the redesign).

#### Scenario: Parity surface unchanged

- **WHEN** the redesigned page is exercised
- **THEN** every write travels the existing `PUT`/`DELETE /api/settings/{key}` endpoints and the parity matrix's settings mapping stays valid

### Requirement: Settings row layout — name left, control right, description beneath

Every settings row SHALL render the item's human label LEFT, its editable control (input or select per type — booleans stay selects) RIGHT on the same line, and a visible left-aligned description line beneath saying what the setting does (not a hover tooltip). Existing metadata SHALL be preserved without loss (badges beside the name; validation/default/take-effect on a metadata line; Clear override beside the control). Secret rows stay locked env-only; registry-table rows are out of scope.

#### Scenario: A settings row renders the pattern

- **WHEN** any settings pane renders a row
- **THEN** the name sits left and the control right on the first line, the description line sits left-aligned beneath it, and the metadata (key, badges, validation, default, take-effect) is all still present

#### Scenario: A secret row stays locked

- **WHEN** the secret item's row renders
- **THEN** it shows no editable control, keeps its "Set via environment" note, and carries its description line

#### Scenario: The agent registry table is unchanged

- **WHEN** the Agents pane renders its registry table
- **THEN** the registry rows keep their existing management layout (name/role/model/icon + inline controls) — the row pattern applies to config items only

### Requirement: Per-item description registry metadata (bounded API delta)

The settings registry SHALL carry a per-item `description` — a concise "what this does" line — for EVERY key, carried on the existing `GET /api/settings` response (and the PUT/DELETE replies) as an ADDITIVE `description` field: an embraced API surface delta with NO new endpoint, scope, or event. Every key SHALL have a non-empty description (unit-enforced). The agent-facing API docs SHALL document the field, including the previously undocumented `group_description` sibling.

#### Scenario: An agent reads the descriptions

- **WHEN** an agent reads `GET /api/settings`
- **THEN** every item carries its `description` alongside the existing fields, and no endpoint/scope/event changed

#### Scenario: Every key carries a description

- **WHEN** the registry is exercised
- **THEN** every key resolves to a non-empty description (unit test pins it), and the page renders a description line for every row

#### Scenario: The API docs carry the field

- **WHEN** the agent-facing API docs are read after this change
- **THEN** the settings response-shape enumeration lists `description` (and `group_description`), and the parity matrix's settings mapping stays valid
