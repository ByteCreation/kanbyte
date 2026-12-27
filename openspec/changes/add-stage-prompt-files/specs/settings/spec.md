# Spec Delta

## ADDED Requirements

### Requirement: Stage prompts settings section

The settings page SHALL render a dedicated **Stage prompts** section — a nav item
preceding Developer (the Developer-last invariant holds) — listing the six stages
in flow order, each with its source badge (`project`/`default`), a markdown
editor, Save (`PUT /api/prompts/{stage}`), and Restore default (`POST
/api/prompts/{stage}/restore-default`). It carries no registry key (prompts are
files, not kanbyte.env entries); edits travel the prompts parity endpoints — no
human-only path.

#### Scenario: The section renders

- **WHEN** the user opens `/settings`
- **THEN** the nav shows Stage prompts before Developer, and its pane lists the six stages with their source badges plus helper text naming the file location (`<project_dir>/kanbyte/prompts/`) and the version-control story

#### Scenario: Editing saves the project file

- **WHEN** the user edits a stage's prompt and presses Save
- **THEN** `PUT /api/prompts/{stage}` fires, the project's file is written, and the badge flips to `project`

#### Scenario: Restore default writes the stock

- **WHEN** the user presses Restore default on a stage
- **THEN** `POST /api/prompts/{stage}/restore-default` fires and the project's file holds the stock content

#### Scenario: The agent path matches the UI path

- **WHEN** an agent with `prompts:write` performs the same edit through the API
- **THEN** the resulting state matches the UI path's (parity, differing only in actor)

## MODIFIED Requirements

### Requirement: Settings shell with section navigation

The settings page SHALL render as a master-detail shell: a vertical section
navigation — one item per registry group, in registry order, plus any dedicated
sections specified by their own requirements (currently: Stage prompts, rendered
before Developer) — plus one content pane for the active section. Selecting a nav
item SHALL show its pane; the active item SHALL be visually distinct and marked
for assistive technology. New registry groups SHALL appear in the nav without
shell changes.

#### Scenario: Navigating sections

- **WHEN** the user selects a different section in the nav
- **THEN** its pane renders with the section's items, and the nav marks the active section

#### Scenario: A new group is added to the registry

- **WHEN** the registry gains a group
- **THEN** the nav shows it and its pane renders its items, with no shell change

### Requirement: Section panes with helper text

Each registry-group pane SHALL show the group label as its heading and the group's
description as helper text when present, and its items with their source badge,
validation, and take-effect. Dedicated (non-registry) sections' panes render as
their own requirements specify. Secret items SHALL stay locked valueless with an
"edit via environment" note.

#### Scenario: Pane rendering

- **WHEN** a section with a description and a secret item renders
- **THEN** the heading + helper line show, items carry their metadata, and the secret item shows no value

### Requirement: Draft-then-save editing

Registry-item pane fields SHALL render as editable drafts (input or select per the
item's type). The pane footer SHALL offer Cancel (discards all drafts, no requests)
and Save (for each registry-item draft differing from its resolved value, one
`PUT /api/settings/{key}` — one `config_changed` event per changed key; successful
saves stand on partial failure). Per-row Clear override SHALL remain available
while a db override exists.

#### Scenario: Saving a section

- **WHEN** the user edits two items in a pane and presses Save
- **THEN** one PUT fires per changed item, each logs its `config_changed` event, and the page reloads showing the new effective values

#### Scenario: Cancel discards drafts

- **WHEN** the user edits drafts and presses Cancel
- **THEN** all drafts revert to their resolved effective values with no requests sent

#### Scenario: Partial save failure

- **WHEN** one item's PUT fails during a section save
- **THEN** the successful saves stand, the failure toasts with the API's message, and that draft stays for correction

#### Scenario: Dedicated sections follow their own editing requirements

- **WHEN** a dedicated (non-registry) section's pane renders
- **THEN** its editing follows that section's own requirements — the Stage prompts pane saves through the prompts parity endpoints, with no `config_changed` event

### Requirement: kanbyte.env — the single source of truth

kanbyte SHALL store every setting in a `kanbyte.env` file — `.kanbyte/kanbyte.env`
(in-project) or `kanbyte/kanbyte.env` (active-dev, app root) — discovered relative
to the CWD, with a `KANBYTE_ENV` env override. Flat `key = value` format (`#`
comments, first-`=` split, raw trimmed values), carrying no secrets (D5), with a
committed `kanbyte.env.example` documenting the shape. The Settings UI, the
parity API, the wizard, and the CLI all read and write this file — it IS the
settings storage.

#### Scenario: A project carries its kanbyte config

- **WHEN** a project adopts kanbyte and completes onboarding
- **THEN** `.kanbyte/kanbyte.env` holds the project's settings; it carries no secrets (D5), so a project may commit it (via the documented CONTENTS-ignore variant) though the install default gitignores the vendor subtree — with `kanbyte.env.example` documenting the shape in the repo

#### Scenario: The same codebase, both layouts

- **WHEN** kanbyte runs from its source repo and from a project's `.kanbyte/`
- **THEN** each finds its own kanbyte.env relative to its CWD (the app root / the `.kanbyte/` root) with no mode flag and no code branch