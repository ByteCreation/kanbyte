# Spec Delta

## Purpose

Defines the board and card presentation and the exact expected behavior of every control, so UI and API stay in parity and agents and humans see the same things.

## ADDED Requirements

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