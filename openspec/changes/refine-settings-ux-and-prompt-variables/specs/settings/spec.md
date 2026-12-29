# Spec Delta

## ADDED Requirements

### Requirement: Destructive actions require confirmation

Every destructive act in kanbyte that cannot be undone within the app SHALL be
gated by a confirmation dialog stating what will be destroyed, that kanbyte
offers no undo, and offering Cancel — dismissing (Cancel / outside click /
Escape) makes NO call and emits NO event. This is a binding policy for ALL
surfaces. The settings surfaces it covers: the Stage prompts Restore default and
the per-row Clear override.

#### Scenario: Restore default confirms first

- **WHEN** the user presses Restore default on a stage
- **THEN** a confirmation dialog states the project's prompt file will be overwritten with the stock (custom content destroyed, no in-app undo) and offers Cancel; dismissing makes no call, and confirming fires `POST /api/prompts/{stage}/restore-default`

#### Scenario: Clear override confirms first

- **WHEN** the user presses Clear override on a settings row
- **THEN** a confirmation dialog states the kanbyte.env entry will be removed (the value falls back to the built-in default, no in-app undo) and offers Cancel; dismissing makes no call, and confirming fires `DELETE /api/settings/{key}`

#### Scenario: Dismissal is inert

- **WHEN** the user dismisses any confirmation dialog (Cancel / outside click / Escape)
- **THEN** no request fires, no event is emitted, and the state is unchanged

### Requirement: Per-field save status feedback

Every settings save SHALL report its outcome on the field that triggered it — a scoped per-row status indicator (green = saved; red = failed + the API's message) — NOT only a global toast. Immediate, debounced, and Clear-override saves report through it; a failed save keeps the field's value for correction. GREEN fades out and dismisses ~3s after landing; RED persists — no fade, no timer — until the field's next save lands. Locked secret rows are exempt.

#### Scenario: A successful save greens the field

- **WHEN** a select/toggle change, a debounced text save, or a Clear override succeeds
- **THEN** that row shows a green saved indicator scoped to the field — not merely a global toast

#### Scenario: A failed save reds the field and keeps the value

- **WHEN** a field's save request fails
- **THEN** that row shows a red indicator carrying the API's message and keeps the field's value for correction; other fields are unaffected

#### Scenario: Success feedback fades after ~3s

- **WHEN** a save succeeds and the row's green indicator has landed
- **THEN** the indicator fades out and auto-dismisses ~3s later with no user action (the config rows and the stage-prompt rows alike — one indicator component), and the row returns to rest

#### Scenario: Error feedback persists until the next save

- **WHEN** a save fails and the row's red indicator is showing
- **THEN** it PERSISTS — no fade, no timer, and it survives the field's edit — until the next save on that field lands: a success replaces it with green (which then fades ~3s), a further failure replaces it with the new API message (still persisting)

## MODIFIED Requirements

### Requirement: Settings header top-right controls

The settings header SHALL gain a right-aligned control group at its top-right
holding the theme toggle and the close control, with the close control furthest
right (mirroring the board header's order). The left side SHALL carry the
KanByte brand (the board header's treatment) followed by the Settings page
label — the "← Board" button is removed and the close control is the sole exit.

#### Scenario: The header's right group renders

- **WHEN** the /settings page loads
- **THEN** the theme toggle and the close control are visible in the header's top-right group, the close control is furthest right, and the left side shows the KanByte brand + Settings label with no "← Board" button

#### Scenario: The brand replaces the back button

- **WHEN** the settings header renders
- **THEN** the KanByte brand sits top-left (the board header's treatment) and no "← Board" button exists anywhere in the header

### Requirement: Close control returns to the board

The settings header's close control SHALL be a keyboard-operable button (a real
`<button>`) rendering the project's existing X icon, labelled "Close settings"
with a stable testid (`settings-close`), and SHALL navigate to the board
(`router.visit('/')`). It is the settings page's SOLE exit affordance — the
"← Board" button is removed.

#### Scenario: Activating the close control loads the board

- **WHEN** the user clicks or keyboard-activates the close control
- **THEN** the board loads (the app URL becomes `/`), and the close control is the only exit in the header (no "← Board" button)

### Requirement: Draft-then-save editing

Registry-item pane fields SHALL render as editable drafts (input or select per the item's type). Saves are IMMEDIATE — no Save click, no page refresh: selects, toggles, and the theme select fire one `PUT /api/settings/{key}` on change (one `config_changed` per changed key); text inputs debounce (~1s idle) into one PUT per field. The sticky Save/Cancel bar is REMOVED; Clear override stays immediate behind its confirmation; each field reports its outcome per-field.

#### Scenario: Saving a section

- **WHEN** the user edits fields in a pane
- **THEN** each changed field auto-saves — selects/toggles fire one `PUT /api/settings/{key}` immediately on change (logging its `config_changed` event), text inputs fire after a ~1s idle pause — the row reflects the new value with no Save click and no page reload

#### Scenario: Cancel discards drafts

- **WHEN** the user edits fields in a pane
- **THEN** there is no Save/Cancel bar — each edit saves on its own trigger, so drafts do not accumulate for a bulk discard; the Cancel affordance is REMOVED with the bar (a failed field keeps its value for correction instead)

#### Scenario: Partial save failure

- **WHEN** one field's PUT fails
- **THEN** that field shows the red per-field indicator with the API's message and keeps its value for correction; the other fields' saves stand

#### Scenario: The theme select applies without a refresh

- **WHEN** the user picks a theme in the Appearance pane
- **THEN** `PUT /api/settings/theme` fires and the app theme flips immediately (no Save click, no manual refresh) — the same optimistic path the board's header toggle already uses

#### Scenario: No sticky save bar remains

- **WHEN** any settings pane renders, at any scroll position
- **THEN** there is no sticky Save/Cancel action bar — every save is automatic and per-field

### Requirement: Stage prompts settings section

The settings page SHALL render a dedicated **Stage prompts** section (nav before
Developer) listing the six stages in flow order — each a source badge
(`project`/`default`) + markdown editor. Edits save AUTOMATICALLY — debounced
(~1s idle), one `PUT /api/prompts/{stage}` per changed stage carrying
`{content, model}`; no `config_changed` (the project's git history is the
version log). Each row's Restore default
(`POST /api/prompts/{stage}/restore-default`) sits behind a confirmation dialog.
The pane carries the variables reference. No registry key; no human-only path.

#### Scenario: The section renders

- **WHEN** the user opens `/settings`
- **THEN** the nav shows Stage prompts before Developer, and its pane lists the six stages with their source badges plus helper text naming the file location (`<project_dir>/kanbyte/prompts/`) and the version-control story, and the variables reference

#### Scenario: Editing saves the project file

- **WHEN** the user edits a stage's prompt and pauses ~1s
- **THEN** a debounced `PUT /api/prompts/{stage}` fires (no Save click), the project's file is written, and the badge flips to `project`

#### Scenario: Restore default confirms then writes the stock

- **WHEN** the user presses Restore default on a stage
- **THEN** a confirmation dialog appears (states the overwrite + no undo + Cancel); confirming fires `POST /api/prompts/{stage}/restore-default` and the project's file holds the stock content; dismissing makes no call

#### Scenario: The agent path matches the UI path

- **WHEN** an agent with `prompts:write` performs the same edit through the API
- **THEN** the resulting state matches the UI path's (parity, differing only in actor)