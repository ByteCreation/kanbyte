# board-ui Specification

## Purpose

Defines the board and card presentation and the exact expected behavior of every control, so UI and API stay in parity and agents and humans see the same things.

## Requirements

### Requirement: Board view with tag filtering

The board SHALL group cards by current stage ticket type and SHALL support filtering by agent-generated tags.

#### Scenario: Tag filter

- **WHEN** a tag filter is applied
- **THEN** only cards carrying the tag are shown

### Requirement: Card anatomy

Each card SHALL show: a 2-line truncated agent-generated title; a tag meta line; a reference/dependencies element; a Review link under the summary; a truncated stage summary; a History dropdown; artifact rows with assigned-agent icons; and the assigned avatar.

#### Scenario: Card render in any state

- **WHEN** a card is rendered in any stage state
- **THEN** all anatomy elements are present as specified

### Requirement: Stage controls

Brief cards SHALL offer Create Spec; Spec cards Create Tasks; Tasks/Review/Test cards SHALL offer Go (start/continue execution of the current stage), Update (send a prompt to the agent executing this ticket), and Brief (restart from learnings). The red X SHALL delete only after a confirmation popup.

#### Scenario: Go executes the stage

- **WHEN** Go is pressed on a Tasks card
- **THEN** execution of the current stage starts and the trigger event is logged

#### Scenario: Update sends prompt to executing agent

- **WHEN** Update is pressed with a prompt
- **THEN** the prompt is sent to the executing agent and logged as an event

### Requirement: Review link prompt channel

The Review link on every card SHALL open a central prompt to the owning KanByte agent to review and edit the ticket.

#### Scenario: Review prompt sent

- **WHEN** the user submits text through the Review link
- **THEN** the owning agent receives the prompt and the message is logged as an event

### Requirement: Green Light control

Pending Brief cards SHALL provide a Green Light control that emits the human green-light event (parity endpoint `POST /api/tickets/{ref}/green-light`); once green-lit the control SHALL disappear.

#### Scenario: Green light via the card

- **WHEN** the human presses Green Light on a pending Brief card
- **THEN** the green-light event is logged with actor human-UI and the card becomes eligible for Create Spec

### Requirement: Todo pause/message popup

The edit control on an in-progress todo SHALL open a popup offering pause or send-message; pause SHALL swap the row icon to a pause icon and pressing it again SHALL resume; send-message SHALL accept a typed prompt delivered to the agent executing the ticket.

#### Scenario: Pause then resume

- **WHEN** pause is chosen and then the pause icon is pressed again
- **THEN** the run pauses with the pause icon shown and resumes on the second press

#### Scenario: Message sent from popup

- **WHEN** a prompt is typed in the send-message popup
- **THEN** the executing agent receives it and an event is logged

### Requirement: Done card has no controls

The Done card SHALL render no footer controls at all; it shows the database id instead.

#### Scenario: Done render

- **WHEN** a Done card is rendered
- **THEN** no action controls appear and the database id is shown

### Requirement: Assign control on cards

Every non-terminal card SHALL offer an Assign control listing the enabled registry agents plus "unassigned"; choosing an agent SHALL set the ticket's assignment through the parity endpoint `POST /api/tickets/{ref}/assign-agent` and the control SHALL reflect the current assignment after the reload. Done cards SHALL render no Assign control.

#### Scenario: Assigning from the board

- **WHEN** the user picks a registry agent from a card's Assign control
- **THEN** the assignment posts through the parity endpoint, an `agent_assigned` event is logged with actor `human-UI`, and the control shows the assignment after the reload

#### Scenario: Unassigning

- **WHEN** the user chooses "unassigned"
- **THEN** the assignment clears through the same endpoint and the control reflects it

### Requirement: Card avatar reflects the assigned agent

The card-level assigned avatar SHALL render the assigned registry agent's icon when the ticket has an assigned agent, and the documented fallback otherwise (todo rows keep resolving their own `assigned_agent` names the same way).

#### Scenario: Card avatar with an assignment

- **WHEN** a ticket is assigned to a registry agent with an icon
- **THEN** the card avatar renders that icon instead of the neutral placeholder

#### Scenario: No assignment

- **WHEN** a ticket has no assigned agent
- **THEN** the card avatar renders the documented neutral fallback

### Requirement: Launch menu control on cards

Every actionable (non-Done) card SHALL render a launch (rocket) icon control on its footer control row that opens a session-management menu. Done cards SHALL render no launch control. The menu SHALL list the ticket's runs (owning run first, then live roster runs) with status, session name, tab presence, and session availability, and SHALL offer per-run Reconnect and Start-new-session actions plus a model choice for restart.

#### Scenario: The menu opens on an actionable card

- **WHEN** the user presses a card's launch icon
- **THEN** the session-management menu lists the ticket's runs with their state and recovery actions

#### Scenario: Done card has no launch control

- **WHEN** a Done card renders
- **THEN** no launch control appears (the footer prohibition applies)

### Requirement: Recovery actions from the menu

Choosing Reconnect SHALL call the reconnect-session parity endpoint and Choosing Start-new-session SHALL call restart-session (with the chosen model when picked); the menu SHALL reflect the result after the reload (server is truth), toast failures through the shared channel, and offer restart when reconnect refuses an unavailable session. The endpoint shown in the menu SHALL be the current global endpoint, read-only.

#### Scenario: Restart with a model choice

- **WHEN** the user starts a new session for a run, picking a registry model
- **THEN** restart posts with that model, the menu reflects the new run after reload, and a `session_recovered` event shows in History

#### Scenario: Reconnect refused

- **WHEN** Reconnect is chosen for a run whose session is unavailable
- **THEN** the 409 toasts and the menu offers Start-new-session for that run

### Requirement: Settings affordance

The board header SHALL provide a Settings affordance (icon button) that navigates to the settings page. It SHALL be keyboard-operable and expose its purpose to assistive technology.

#### Scenario: Opening settings from the board

- **WHEN** the user activates the Settings affordance
- **THEN** the settings page loads showing all configurable items with their effective values and sources

### Requirement: Theme persists through the settings store

The theme toggle SHALL persist the explicit choice through the server-side settings store (key `theme`; unset = follow the OS `prefers-color-scheme`), and the FOUC-safe head script SHALL apply the server-rendered theme before first paint. The toggle SHALL write optimistically and revert with a surfaced error if the write fails. The previously used client-side storage SHALL no longer be read or written.

#### Scenario: Toggle persists across browsers and reloads

- **WHEN** the user toggles to dark and reloads in any browser
- **THEN** the server-rendered head script applies dark before first paint, and the choice is visible via `GET /api/settings`

#### Scenario: Theme unset follows the OS

- **WHEN** no theme override exists and the OS prefers light
- **THEN** the board renders light before first paint

#### Scenario: Failed write reverts

- **WHEN** the settings write for the theme fails
- **THEN** the toggle reverts to the last known theme and the error is surfaced

### Requirement: Light/dark theme toggle

The board SHALL offer a theme toggle that switches between a light theme and a dark theme, SHALL persist the user's explicit choice across reloads, and SHALL default to the OS `prefers-color-scheme` when no choice has been made. The toggle SHALL be operable by keyboard and SHALL expose its state to assistive technology.

#### Scenario: Toggling to light

- **WHEN** the board is in dark mode and the user presses the theme toggle
- **THEN** the `.dark` class is removed from the document, the board renders its light variants, and the choice is persisted

#### Scenario: Choice persists across reloads

- **WHEN** the user has toggled to light and reloads the board
- **THEN** the board renders light without a flash of the dark theme (the stored choice is applied before first paint)

#### Scenario: No stored choice follows the OS

- **WHEN** the user has never toggled and the OS prefers dark
- **THEN** the board renders dark; when the OS prefers light, it renders light

#### Scenario: Assistive technology

- **WHEN** a screen reader focuses the theme toggle
- **THEN** it announces its label and pressed state, and it is reachable and operable by keyboard

### Requirement: Review control on the footer row

The Review control SHALL render as a button on the card's footer control row — the same row as the stage controls and the red X — on every card that renders footer controls. Done cards SHALL render no Review control. This supersedes the foundation card-anatomy text "Review link under the summary" and the every-card-including-Done reading of the review-link channel; the endpoint's 409 refusal on Done remains the API's defense.

#### Scenario: Review button on an actionable card

- **WHEN** a non-Done card renders its footer control row
- **THEN** the Review button sits on that row with the stage controls and the red X, opens the review prompt, and submitting posts to the review-prompt parity endpoint

#### Scenario: Done card has no Review control

- **WHEN** a Done card renders
- **THEN** no Review control appears anywhere on the card (read-only anatomy + History dropdown stay)

### Requirement: Todo description edit from the board

The popup opened by an in-progress todo's edit control SHALL offer description editing, saving through the existing `PATCH /api/todos/{todo_id}` parity endpoint, which logs the existing `todo_description_updated` event. Record-only, future, and complete rows SHALL stay display-only; paused rows SHALL keep the pause-icon-as-resume behavior. The endpoint's parity-matrix row SHALL read dual.

#### Scenario: Editing a todo description

- **WHEN** the user chooses "Edit description…" on an in-progress todo's popup, types a blocker note, and saves
- **THEN** the todo's description updates on the server, a `todo_description_updated` event is logged, the card reloads showing the new text, and no artifact version changes

#### Scenario: Record-only rows stay display-only

- **WHEN** a record-only todo row renders
- **THEN** it carries no edit control and no popup

### Requirement: Artifact rows expand to full todo details

Each artifact row SHALL render the wireframe's expand chevron and SHALL expand to show the todo's full details — full id, status, assigned agent, and the untruncated description — from data already carried in the card payload. Expansion SHALL be client-side rendering only: no endpoint, no event, no parity row.

#### Scenario: Expanding an artifact row

- **WHEN** the user presses an artifact row's chevron
- **THEN** the row expands to the todo's full details without any network call, and pressing it again collapses the row

### Requirement: Board header control order

The board header SHALL lay out its controls left to right: the KanByte brand title, the Live connection indicator, the New Brief creation affordance, and the tag filter (the All control plus the tag tabs as they appear). The theme toggle and the settings affordance SHALL be right-aligned, with the settings affordance at the furthest-right position. Repositioning SHALL NOT change any control's behavior, endpoint wiring, or assistive-technology labels.

#### Scenario: Header renders in the pinned order

- **WHEN** the board header renders
- **THEN** the controls appear in order — brand, Live, New Brief, tag filter, then right-aligned theme toggle and settings (furthest right)

#### Scenario: Narrow viewport wraps without reordering

- **WHEN** the viewport is too narrow for one row
- **THEN** the controls wrap while preserving the pinned order

#### Scenario: Controls behave exactly as before

- **WHEN** a header control is activated after the reorder
- **THEN** it performs its pre-existing action through its pre-existing endpoint, with its labels and test ids unchanged
