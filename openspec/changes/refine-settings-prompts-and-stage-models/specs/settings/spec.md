# Spec Delta

## ADDED Requirements

### Requirement: Settings header Live indicator

The settings header SHALL carry the board's Live indicator (the SSE connection
state) immediately after the KanByte brand — a green dot + "Live" while
connected, an amber dot + "Reconnecting…" otherwise — matching the board header's
pinned brand → Live order. The settings page SHALL obtain the connection state
from the live event stream. The board header's pinned order + behavior SHALL NOT
regress.

#### Scenario: The indicator renders after the brand

- **WHEN** the /settings page loads
- **THEN** the Live indicator is visible immediately after the KanByte brand (a green dot + "Live" while the event stream is connected, an amber dot + "Reconnecting…" otherwise), matching the board header's brand → Live order

#### Scenario: The board header does not regress

- **WHEN** the settings page obtains the event-stream state
- **THEN** the board header's pinned order (brand → Live → New Brief → tag filter; theme + gear right-aligned) and behavior are unchanged — the settings indicator is additive

## MODIFIED Requirements

### Requirement: Stage prompts settings section

The settings page SHALL render a dedicated **Prompts** section (nav before
Developer) listing the six stages — each a source badge + editor + model selector
(discovered models + "Use default"). Edits save AUTOMATICALLY — the content
editor debounces (~1s idle) and the model selector saves IMMEDIATELY, each
firing ONE `PUT /api/prompts/{stage}` carrying `{content, model}`; no
`config_changed`.
Restore default sits behind a confirmation (prompt CONTENT only; the model is
preserved). The pane carries the variables reference. No registry key; no
human-only path.

#### Scenario: The section renders

- **WHEN** the user opens `/settings`
- **THEN** the nav shows Prompts before Developer, and its pane lists the six stages with their source badges, a per-stage model selector (the discovered models + a "Use default" fall-through option), the helper text naming the file location (`<project_dir>/kanbyte/prompts/`) and the version-control story, and the variables reference

#### Scenario: Editing saves content and model

- **WHEN** the user edits a stage's prompt (pausing ~1s for the debounce) or selects a stage model (immediate)
- **THEN** `PUT /api/prompts/{stage}` fires carrying the content and the model, the project's file is written, and the badge flips to `project` in place

#### Scenario: Restore default preserves the model

- **WHEN** the user presses Restore default on a stage
- **THEN** a confirmation dialog appears (states the prompt content will be overwritten with stock, the model selection is preserved, no in-app undo of the content, Cancel); confirming fires `POST /api/prompts/{stage}/restore-default` and the file holds the stock content + the stage's model; dismissing makes no call

#### Scenario: The agent path matches the UI path

- **WHEN** an agent with `prompts:write` performs the same edit (content or model) through the API
- **THEN** the resulting state matches the UI path's (parity, differing only in actor)

### Requirement: Destructive actions require confirmation

Every destructive act in kanbyte that cannot be undone within the app SHALL be
gated by a confirmation dialog stating what will be destroyed, that kanbyte
offers no undo, and offering Cancel — dismissing (Cancel / outside click /
Escape) makes NO call and emits NO event. This is a binding policy for ALL
surfaces. The settings surfaces it covers: the Prompts Restore default (the
prompt content is overwritten; the model selection is preserved) and the per-row
Clear override.

#### Scenario: Restore default confirms first

- **WHEN** the user presses Restore default on a stage
- **THEN** a confirmation dialog states the project's prompt content will be overwritten with the stock (custom content destroyed, no in-app undo), that the stage's model selection is preserved, and offers Cancel; dismissing makes no call, and confirming fires `POST /api/prompts/{stage}/restore-default`

#### Scenario: Clear override confirms first

- **WHEN** the user presses Clear override on a settings row
- **THEN** a confirmation dialog states the kanbyte.env entry will be removed (the value falls back to the built-in default, no in-app undo) and offers Cancel; dismissing makes no call, and confirming fires `DELETE /api/settings/{key}`

#### Scenario: Dismissal is inert

- **WHEN** the user dismisses any confirmation dialog (Cancel / outside click / Escape)
- **THEN** no request fires, no event is emitted, and the state is unchanged