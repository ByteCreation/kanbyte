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

Registry-item fields SHALL render as editable drafts (input, select, or
switch — booleans render as switches). Saves are IMMEDIATE — no Save click, no
refresh: selects, toggles, and the theme select fire one `PUT /api/settings/{key}`
on change (one `config_changed` per key); text inputs debounce (~1s idle) into
one PUT per field. The sticky bar is REMOVED; outcomes report per-field (green
fades ~3s; red persists until the next save). Clear override stays immediate
behind its confirmation.

#### Scenario: Saving a section

- **WHEN** the user edits items in a pane
- **THEN** each changed field auto-saves (selects/toggles fire one PUT on change; text after ~1s idle), each logs its `config_changed` event, and the row reflects the new value in place — no Save click, no page reload

#### Scenario: Cancel discards drafts

- **WHEN** the user edits fields in a pane
- **THEN** there is no Save/Cancel bar — each edit saves on its own trigger, so drafts do not accumulate for a bulk discard; the Cancel affordance is REMOVED with the bar (a failed field keeps its value for correction instead)

#### Scenario: Partial save failure

- **WHEN** one field's PUT fails
- **THEN** that field shows the red per-field indicator with the API's message and keeps its value for correction; the other fields' saves stand

#### Scenario: The sticky bar is gone

- **WHEN** the user scrolls a long settings pane, at any position
- **THEN** there is no sticky Save/Cancel action bar — every save is automatic and per-field

#### Scenario: Dedicated sections save automatically

- **WHEN** the Stage prompts pane renders
- **THEN** its edits save automatically (the content editor debounces ~1s idle; the model selector saves immediately), one `PUT /api/prompts/{stage}` per changed stage carrying `{content, model}`, no `config_changed` event