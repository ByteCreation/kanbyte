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

Registry-item pane fields SHALL render as editable drafts (input or select per
the item's type). The settings page SHALL carry ONE sticky action bar — always
visible regardless of scroll — holding a single Save and Cancel. Save commits the
active section's drafts: registry items fire one `PUT /api/settings/{key}` per
changed item (one `config_changed` event per changed key). Cancel discards the
active section's drafts, no requests. Per-row Clear override remains, gated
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

### Requirement: Stage prompts settings section

The settings page SHALL render a dedicated **Stage prompts** section (nav before
Developer) listing the six stages in flow order — each a source badge
(`project`/`default`) + markdown editor. Edits save through the sticky action bar
(one `PUT /api/prompts/{stage}` per changed stage; no `config_changed`). Each
row's Restore default (`POST /api/prompts/{stage}/restore-default`) sits behind a
confirmation dialog. The pane carries the variables reference. No registry key;
no human-only path.

#### Scenario: The section renders

- **WHEN** the user opens `/settings`
- **THEN** the nav shows Stage prompts before Developer, and its pane lists the six stages with their source badges plus helper text naming the file location (`<project_dir>/kanbyte/prompts/`) and the version-control story, and the variables reference

#### Scenario: Editing saves the project file

- **WHEN** the user edits a stage's prompt and presses the sticky Save
- **THEN** `PUT /api/prompts/{stage}` fires, the project's file is written, and the badge flips to `project`

#### Scenario: Restore default confirms then writes the stock

- **WHEN** the user presses Restore default on a stage
- **THEN** a confirmation dialog appears (states the overwrite + no undo + Cancel); confirming fires `POST /api/prompts/{stage}/restore-default` and the project's file holds the stock content; dismissing makes no call

#### Scenario: The agent path matches the UI path

- **WHEN** an agent with `prompts:write` performs the same edit through the API
- **THEN** the resulting state matches the UI path's (parity, differing only in actor)