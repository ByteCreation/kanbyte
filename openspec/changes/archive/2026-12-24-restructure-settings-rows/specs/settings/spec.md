# Spec Delta

## Purpose

Restructures EVERY settings row to the owner's pattern — the field name on the left, the editable control on the right, a concise "what this does" description line beneath (left-aligned) — over the settings parity surface, accepting one bounded API delta: the additive per-item `description` field.

## ADDED Requirements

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