# ticket-lifecycle Specification

## Purpose

Defines the kanbyte ticket as a work item: how it is created, how it advances through the stages in place, how it is soft-deleted and restored, how it terminates at Done, and how it can be restarted.

## Requirements

### Requirement: Ticket creation via agent or API

The KanByte agent (running in OpenCode) or the Web UI/Overseer SHALL create a ticket (including its opening Brief), populating the UI required fields: title, unique reference, description, tags, references and dependencies.

#### Scenario: Agent creates a ticket

- **WHEN** an agent POSTs a new ticket with title and seed content
- **THEN** the ticket is stored with a unique reference id, status active, and its tags/references/dependencies recorded

### Requirement: Ticket status lifecycle

A ticket SHALL carry a status from: pending (created, awaiting green light), green-lit, in-progress (its stage actions triggered), closed (successor ticket generated), done (terminal), inactive (soft-deleted).

#### Scenario: Predecessor marked in-progress

- **WHEN** a stage's actions are triggered
- **THEN** the predecessor ticket is marked in-progress until its successor ticket is generated

### Requirement: Tags are agent-generated

The ticket card meta line SHALL display agent-generated tags.

#### Scenario: Tags assigned on brief

- **WHEN** a Brief ticket is generated
- **THEN** the card meta line shows agent-generated tags

### Requirement: Soft delete with confirmation

Deletion SHALL set the ticket status to inactive only after an explicit UI confirmation and SHALL never hard-delete; an agent SHALL be able to restore an inactive ticket.

#### Scenario: Confirmed delete

- **WHEN** the user confirms the delete popup
- **THEN** the ticket status becomes inactive and the delete is logged as an event

#### Scenario: Unconfirmed delete is refused

- **WHEN** the delete popup is dismissed
- **THEN** the ticket remains active and no event is logged

#### Scenario: Agent restores an accidentally deleted ticket

- **WHEN** an agent requests restore of an inactive ticket
- **THEN** the ticket returns to active and the restore is logged as an event

### Requirement: Done is terminal and preserved

When a Done ticket is generated the chain SHALL close; the ticket and all of its data SHALL remain in the database and no further action SHALL be accepted on it.

#### Scenario: Done reached

- **WHEN** all tests pass and the Done ticket is generated
- **THEN** no action is accepted on the ticket and all its data remain queryable

### Requirement: Done card shows database id

The Done card SHALL display the ticket's database id so a human or an agent can look up the ticket's history.

#### Scenario: Viewing a Done card

- **WHEN** a Done card is rendered
- **THEN** it shows the database reference id

### Requirement: Restart via Brief

At any point the Brief action SHALL generate a new Brief ticket seeded with everything learned across the existing chain, while preserving all existing tickets and their history.

#### Scenario: Brief restart from a later stage

- **WHEN** the Brief action is triggered on a Tasks-stage card
- **THEN** a new Brief ticket is created carrying prior learnings and all existing tickets remain stored
