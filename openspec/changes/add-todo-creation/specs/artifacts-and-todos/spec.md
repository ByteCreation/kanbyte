# Spec Delta

## Purpose

Wires the todo write path the flow requires but the foundation left unwired: an agent (or any TicketsWrite/TodosWrite caller) can create todo items on a ticket — each carrying its own description — and edit a todo's description, so the Tasks stage can populate a task card and the Review/Test stages can record findings and blockers.

## ADDED Requirements

### Requirement: Todo creation

A caller SHALL be able to create a todo item on a ticket via `POST /api/tickets/{reference}/todos`, which ensures the ticket's artifact exists, mints a never-reused todo reference, and attaches the todo to it with an optional description, assigned agent, and initial status. Creation SHALL be logged as a `TodoCreated` event on the ticket.

#### Scenario: Agent tasks out a spec

- **WHEN** the owning agent of a Tasks ticket posts `{ "description": "Implement the ingest endpoint" }` to the ticket's todos endpoint
- **THEN** a todo with a unique reference and that description exists on the ticket's artifact, a `TodoCreated` event is on the ticket History, and the card renders the todo with its description

#### Scenario: Creation ensures the artifact

- **WHEN** a todo is created on a ticket that has no artifact yet
- **THEN** the ticket's artifact is created and the todo attaches to it (no orphan, no failure)

#### Scenario: Description is optional

- **WHEN** a todo is created without a description
- **THEN** the todo exists with a null description and the card renders the row without description text

### Requirement: Todo description edit

A caller SHALL be able to update a todo's description via `PATCH /api/todos/{todo_id}`, logged as a `TodoDescriptionUpdated` event, so a blocker or refinement can be recorded on the todo item without forking the artifact version.

#### Scenario: Blocker recorded on a todo

- **WHEN** the executing agent patches a todo's description with a blocker note
- **THEN** the todo's description is updated, a `TodoDescriptionUpdated` event is logged, and the artifact versions are unchanged

#### Scenario: Unknown todo

- **WHEN** a description update targets a todo id that does not exist
- **THEN** the request fails with 422 and no event is logged

#### Scenario: Creation mints the never-reused reference

- **WHEN** `POST /api/tickets/{reference}/todos` creates a todo
- **THEN** the todo's reference is a globally unique id minted at creation, guarded by the unique constraint, and preserved across every ticket version and rework lineage the todo later appears in