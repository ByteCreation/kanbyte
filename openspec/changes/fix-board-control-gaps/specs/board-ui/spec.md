# Spec Delta

## Purpose

Corrects the board's control surface after a full functional review: the Review control becomes a footer-row button (Done cards excluded), the todo description edit gains a human control on the existing endpoint, and the wireframe's artifact-row chevron renders as client-only todo-detail expansion.

## ADDED Requirements

### Requirement: Review control on the footer row

The Review control SHALL render as a button on the card's footer control row — the same row as the stage controls and the red X — on every card that renders footer controls. Done cards SHALL render no Review control (the footer prohibition of the Done-card requirement applies; the review-prompt endpoint's 409 refusal on Done tickets remains the API's defense). This requirement supersedes the foundation card-anatomy text "Review link under the summary" and the every-card-including-Done reading of the review-link channel.

#### Scenario: Review button on an actionable card

- **WHEN** a non-Done card renders its footer control row
- **THEN** the Review button sits on that row with the stage controls and the red X, opens the review prompt, and submitting posts to the review-prompt parity endpoint

#### Scenario: Done card has no Review control

- **WHEN** a Done card renders
- **THEN** no Review control appears anywhere on the card (read-only anatomy + History dropdown stay)

### Requirement: Todo description edit from the board

The popup opened by an in-progress todo's edit control SHALL offer description editing: the user SHALL be able to type a replacement description and save it through the existing todo-description parity endpoint (`PATCH /api/todos/{todo_id}`), which SHALL log the existing `todo_description_updated` event. Record-only, future, and complete rows SHALL stay display-only; paused rows SHALL keep the pause-icon-as-resume behavior. The endpoint's parity-matrix row SHALL read dual (UI control + agent writes).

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