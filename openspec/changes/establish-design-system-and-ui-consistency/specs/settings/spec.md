# Spec Delta

## MODIFIED Requirements

### Requirement: Settings row layout — name left, control right, description beneath

Every settings row SHALL render the item's human label LEFT, its editable control
(input, select, or switch per type — booleans render as switches) RIGHT on the
same line, and a visible left-aligned description line beneath saying what the
setting does (not a hover tooltip). Existing metadata SHALL be preserved (badges
beside the name; validation/default/take-effect on a metadata line; Clear
override beside the control). Secret rows stay locked env-only; registry-table
rows are out of scope.

#### Scenario: A settings row renders the pattern

- **WHEN** any settings pane renders a row
- **THEN** the name sits left and the control right on the first line, the description line sits left-aligned beneath it, and the metadata (key, badges, validation, default, take-effect) is all still present

#### Scenario: A secret row stays locked

- **WHEN** the secret item's row renders
- **THEN** it shows no editable control, keeps its "Set via environment" note, and carries its description line

#### Scenario: A boolean row renders a switch

- **WHEN** a boolean setting's row renders
- **THEN** its control is a Switch (`role="switch"`, `aria-checked` = the value), not a true/false select, and the setting's key + save endpoint are unchanged

#### Scenario: The agent registry table is unchanged

- **WHEN** the Agents pane renders its registry table
- **THEN** the registry rows keep their existing management layout (name/role/model/icon + inline controls) — the row pattern applies to config items only

### Requirement: Draft-then-save editing

Registry-item pane fields SHALL render as editable drafts (input, select, or
switch per the item's type — booleans render as switches). The settings page
SHALL carry ONE sticky action bar holding a single Save and Cancel. Save commits
the active section's drafts: registry items fire one `PUT /api/settings/{key}`
per changed item (one `config_changed` event per changed key). Cancel discards
the active section's drafts, no requests. Per-row Clear override remains, gated
behind a confirmation.

#### Scenario: Saving a section

- **WHEN** the user edits two items in a pane and presses the sticky Save
- **THEN** one PUT fires per changed item, each logs its `config_changed` event, and the page reloads showing the new effective values — and the Save was visible without scrolling

#### Scenario: Cancel discards drafts

- **WHEN** the user edits drafts and presses Cancel
- **THEN** all of the active section's drafts revert to their resolved effective values with no requests sent

#### Scenario: Partial save failure

- **WHEN** one item's PUT fails during a section save
- **THEN** the successful saves stand, the failure toasts with the API's message, and that draft stays for correction

#### Scenario: The sticky bar is always visible

- **WHEN** the user scrolls a long settings pane
- **THEN** the sticky action bar (Save + Cancel) remains in the viewport regardless of scroll position

#### Scenario: Dedicated sections save through the bar

- **WHEN** the Stage prompts pane renders
- **THEN** its edits save through the same sticky bar via the prompts parity endpoints (one `PUT /api/prompts/{stage}` per changed stage, no `config_changed` event)

### Requirement: Theme quick access mirrors the board toggle

The settings header's theme control SHALL mirror the board's contract: a Switch
(`role="switch"`, `aria-checked` carries the dark state, keyboard-operable) with
a sun/moon icon and conditional `aria-label`/`title`, writing optimistically
through the EXISTING `PUT /api/settings/theme` with revert + surfaced error on
failure (`lib/theme`). The Appearance pane's theme row stays — the header control
is additive quick access. No endpoint/scope/event changes.

#### Scenario: The header toggle flips the theme

- **WHEN** the user activates the header theme Switch
- **THEN** a `PUT /api/settings/theme` request fires (optimistic), the applied theme flips, and the Switch's `aria-checked` updates; on failure the theme reverts and the error is surfaced

#### Scenario: The Appearance theme row coexists

- **WHEN** the Appearance pane renders
- **THEN** its theme row is still present and saves through the pane — the header control neither removes nor replaces it