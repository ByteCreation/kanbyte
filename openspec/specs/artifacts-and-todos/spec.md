# artifacts-and-todos Specification

## Purpose

Defines versioned stage artifacts and their todos/tests: unique identifiers that survive every stage, the status lifecycle, assigned agents, first-class dependencies, and rework lineage.

## Requirements

### Requirement: Versioned immutable artifacts

Each stage ticket SHALL own an artifact (brief, spec, task list, review, test plan, done summary) whose versions are immutable once written; regeneration appends a new version and never overwrites.

#### Scenario: Artifact regenerated

- **WHEN** an artifact is regenerated
- **THEN** a new version is appended and prior versions remain readable

### Requirement: Unique todo identifiers

Every todo/test item SHALL carry a globally unique reference id that is never reused and is preserved across all ticket versions and the full ticket history.

#### Scenario: Todo identity survives rework

- **WHEN** a todo appears on the ticket both before and after a rework cycle
- **THEN** its unique id is traceable through history without collision or loss

### Requirement: Todo status lifecycle

Todos SHALL support the statuses future, in-progress, complete, paused, and record-only; record-only todos (review findings) are display-only and greyed out.

#### Scenario: Record-only todo

- **WHEN** a review finding todo is rendered
- **THEN** it is greyed out and cannot be actioned

### Requirement: Assigned agent per row

Each task/review/test row SHALL display its assigned agent identity (the agent-chosen icon).

#### Scenario: Row rendering

- **WHEN** an artifact row is rendered
- **THEN** it displays the assigned agent icon/identity

### Requirement: First-class dependencies

Dependencies SHALL be first-class edges: todo-to-todo within a ticket (e.g. task 1 before task 2, todo 2 before todo 3) and todo/test-to-ticket. Dependencies SHALL gate execution order.

#### Scenario: Dependency gating

- **WHEN** a todo depends on an incomplete todo
- **THEN** its execution is blocked until the dependency completes

### Requirement: Test todos include UI tests

Test artifacts SHALL include unit, integration and UI test todos.

#### Scenario: Test plan generated

- **WHEN** a Test ticket is generated
- **THEN** its todos cover unit, integration and UI tests

### Requirement: Rework lineage

Rework tickets' todos SHALL link to the findings (failed tests, review gaps) that caused the rework.

#### Scenario: Test-fail rework carries findings

- **WHEN** a test failure spawns a new Tasks ticket
- **THEN** the new todos carry lineage to the failed test findings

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
