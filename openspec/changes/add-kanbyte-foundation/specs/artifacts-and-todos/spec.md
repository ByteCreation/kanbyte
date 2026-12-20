# Spec Delta

## Purpose

Defines versioned stage artifacts and their todos/tests: unique identifiers that survive every stage, the status lifecycle, assigned agents, first-class dependencies, and rework lineage.

## ADDED Requirements

### Requirement: Versioned immutable artifacts

Each stage ticket SHALL own an artifact (brief, spec, task list, review, test plan, done summary) whose versions are immutable once written; regeneration appends a new version and never overwrites.

#### Scenario: Artifact regenerated

- **WHEN** an artifact is regenerated
- **THEN** a new version is appended and prior versions remain readable

### Requirement: Unique todo identifiers

Every todo/test item SHALL carry a globally unique reference id that is never reused and is preserved across all ticket versions and the full ticket history.

#### Scenario: Todo identity survives rework

- **WHEN** a todo appears on both an original and a rework ticket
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